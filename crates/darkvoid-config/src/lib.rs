use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Stability tier for every DarkVoid configuration setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigTier {
    /// Supported default-safe setting exposed directly in UI and presets.
    Stable,
    /// Opt-in feature or tuning knob still undergoing multi-GPU validation.
    Experimental,
    /// Diagnostic, tracing, or workaround flag intended for troubleshooting.
    Debug,
}

/// Metadata entry mapping a typed `graphics.json` field to legacy env overrides.
#[derive(Debug, Clone, Copy)]
pub struct SettingMeta {
    pub key: &'static str,
    pub tier: ConfigTier,
    pub legacy_env: Option<&'static str>,
    pub default_value: &'static str,
    pub description: &'static str,
}

/// Canonical registry of Phase 1 settings replacing scattered `LARP_*` / `KELVAROQ_*` env vars.
pub const SETTING_REGISTRY: &[SettingMeta] = &[
    SettingMeta {
        key: "frame_pacing.smooth_enabled",
        tier: ConfigTier::Stable,
        legacy_env: Some("LARP_FRAME_PACING"),
        default_value: "true",
        description: "Adaptive smooth frame pacer (yields automatically to DLSS/FSR/XeSS FG).",
    },
    SettingMeta {
        key: "frame_pacing.waitable_timer",
        tier: ConfigTier::Stable,
        legacy_env: Some("LARP_FRAME_WAITABLE_TIMER"),
        default_value: "true",
        description: "Use reusable high-resolution Windows waitable timer for frame limiting.",
    },
    SettingMeta {
        key: "frame_pacing.cap_mode",
        tier: ConfigTier::Stable,
        legacy_env: None,
        default_value: "displayed",
        description: "Frame-rate cap counts either displayed (post-FG) or rendered frames.",
    },
    SettingMeta {
        key: "gpu.indirect_guard",
        tier: ConfigTier::Debug,
        legacy_env: Some("KELVAROQ_INDIRECT_GUARD"),
        default_value: "false",
        description: "Indirect-draw barrier guard (default off on all GPUs per Kelvaroq 233b89f).",
    },
    SettingMeta {
        key: "gpu.vram_spill_allowed",
        tier: ConfigTier::Stable,
        legacy_env: Some("KELVAROQ_VRAM_SPILL"),
        default_value: "false",
        description: "Allow host RAM spill on VRAM overrun (default off per Kelvaroq test.46).",
    },
    SettingMeta {
        key: "gpu.driver_cache_warm",
        tier: ConfigTier::Stable,
        legacy_env: Some("LARP_DRIVER_CACHE_WARM"),
        default_value: "auto",
        description: "RAM-safe NVIDIA DXCache warm probe mode (auto|on|off).",
    },
    SettingMeta {
        key: "gpu.dstorage_store_zlib",
        tier: ConfigTier::Experimental,
        legacy_env: Some("LARP_DSTORAGE_STORE_ZLIB"),
        default_value: "false",
        description: "Persist decompressed zlib DirectStorage cache to disk (off avoids 6s freezes).",
    },
    SettingMeta {
        key: "gpu.queue_coalesce",
        tier: ConfigTier::Experimental,
        legacy_env: Some("LARP_QUEUE_COALESCE"),
        default_value: "false",
        description: "Opt-in submission queue coalescing with CPU/GPU overlap guards.",
    },
    SettingMeta {
        key: "shaders.cut_toggles",
        tier: ConfigTier::Debug,
        legacy_env: None,
        default_value: "[]",
        description: "Active Kelvaroq-style shader cut directories (e.g., WIDE_TILES, SHADOW_LOOPS).",
    },
    SettingMeta {
        key: "shaders.reject_stale_pack",
        tier: ConfigTier::Stable,
        legacy_env: None,
        default_value: "true",
        description: "Reject outdated 8-bit lighting-tile shader packs at startup.",
    },
    SettingMeta {
        key: "diagnostics.hitch_threshold_ms",
        tier: ConfigTier::Debug,
        legacy_env: Some("LARP_HITCH_MS"),
        default_value: "65",
        description: "Log frame intervals meeting or exceeding this threshold (0 disables).",
    },
    SettingMeta {
        key: "diagnostics.hitch_detail",
        tier: ConfigTier::Debug,
        legacy_env: Some("LARP_LOG_HITCH_DETAIL"),
        default_value: "false",
        description: "Emit per-phase CPU submission breakdown on long frames.",
    },
    SettingMeta {
        key: "autoscaler.enabled",
        tier: ConfigTier::Experimental,
        legacy_env: None,
        default_value: "false",
        description: "Enable DarkVoid's per-scene dynamic render-scale headroom controller.",
    },
    SettingMeta {
        key: "autoscaler.target_fps",
        tier: ConfigTier::Experimental,
        legacy_env: None,
        default_value: "60",
        description: "Target base FPS for the dynamic headroom auto-scaler (e.g., 40 or 60).",
    },
    SettingMeta {
        key: "autoscaler.min_render_scale_pct",
        tier: ConfigTier::Experimental,
        legacy_env: None,
        default_value: "50",
        description: "Lower bound for dynamic internal render scale percentage (50..=100).",
    },
    SettingMeta {
        key: "autoscaler.max_render_scale_pct",
        tier: ConfigTier::Experimental,
        legacy_env: None,
        default_value: "100",
        description: "Upper bound for dynamic internal render scale percentage (50..=100).",
    },
    SettingMeta {
        key: "autoscaler.hysteresis_frames",
        tier: ConfigTier::Experimental,
        legacy_env: None,
        default_value: "180",
        description: "Sustained frames required outside target band before stepping scale.",
    },
    SettingMeta {
        key: "autoscaler.cooldown_frames",
        tier: ConfigTier::Experimental,
        legacy_env: None,
        default_value: "240",
        description: "Cooldown frames after a scale change to prevent visible quality popping.",
    },
];

/// Unified DarkVoid `graphics.json` schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsConfig {
    pub schema_version: u32,
    pub frame_pacing: FramePacingConfig,
    pub gpu: GpuConfig,
    pub shaders: ShaderConfig,
    pub diagnostics: DiagnosticsConfig,
    pub autoscaler: AutoScalerConfig,
}

impl Default for GraphicsConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            frame_pacing: FramePacingConfig::default(),
            gpu: GpuConfig::default(),
            shaders: ShaderConfig::default(),
            diagnostics: DiagnosticsConfig::default(),
            autoscaler: AutoScalerConfig::default(),
        }
    }
}

/// Experimental per-scene dynamic headroom auto-scaler settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoScalerConfig {
    pub enabled: bool,
    pub target_fps: u32,
    /// Minimum internal render scale as an integer percentage (50..=100).
    pub min_render_scale_pct: u32,
    /// Maximum internal render scale as an integer percentage (50..=100).
    pub max_render_scale_pct: u32,
    /// Consecutive frames outside the deadband before stepping scale.
    pub hysteresis_frames: u32,
    /// Minimum frames to wait after any scale adjustment.
    pub cooldown_frames: u32,
}

impl Default for AutoScalerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            target_fps: 60,
            min_render_scale_pct: 50,
            max_render_scale_pct: 100,
            hysteresis_frames: 180,
            cooldown_frames: 240,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameCapMode {
    Displayed,
    Rendered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FramePacingConfig {
    pub smooth_enabled: bool,
    pub waitable_timer: bool,
    pub cap_mode: FrameCapMode,
    pub frame_rate_cap: u32,
}

impl Default for FramePacingConfig {
    fn default() -> Self {
        Self {
            smooth_enabled: true,
            waitable_timer: true,
            cap_mode: FrameCapMode::Displayed,
            frame_rate_cap: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheWarmMode {
    Auto,
    On,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GpuConfig {
    pub indirect_guard: bool,
    pub vram_spill_allowed: bool,
    pub driver_cache_warm: CacheWarmMode,
    pub dstorage_store_zlib: bool,
    pub queue_coalesce: bool,
}

impl Default for GpuConfig {
    fn default() -> Self {
        Self {
            // Default off per Kelvaroq commit 233b89f ("Turn the indirect guard off by default on AMD cards").
            indirect_guard: false,
            // Default off per Kelvaroq native/engine-switches.txt (KELVAROQ_VRAM_SPILL=0).
            vram_spill_allowed: false,
            driver_cache_warm: CacheWarmMode::Auto,
            // Default off per VODKA 0.9.0 fix #4993.
            dstorage_store_zlib: false,
            queue_coalesce: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShaderConfig {
    pub cut_toggles: Vec<String>,
    pub reject_stale_pack: bool,
}

impl Default for ShaderConfig {
    fn default() -> Self {
        Self {
            cut_toggles: Vec::new(),
            reject_stale_pack: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagnosticsConfig {
    pub hitch_threshold_ms: u32,
    pub hitch_detail: bool,
}

impl Default for DiagnosticsConfig {
    fn default() -> Self {
        Self {
            hitch_threshold_ms: 65,
            hitch_detail: false,
        }
    }
}

/// Retired shaders mirrored from `upstream/vodka-src/crates/larp-gpu/src/retired_shaders.rs`.
pub const RETIRED_SHADERS: &[&str] = &[
    "adc5c689b0552cc2.mesh",
    "89a622617919c92a.mesh",
    "a6a6702e5c2a8ba9.mesh",
    "b7a81f5b96f4ca93.mesh",
    "64ea0f3428db6a24.pixel",
    "6539386abadf88c7.pixel",
    "43e24028d4a1faef.pixel",
    "43fc2af1f70920f1.pixel",
    "456f02b52910aabc.pixel",
    "2d0cace65bc05bb2.pixel",
    "e732a8b4bea4c0dd.vertex",
    "1d7b30217b395cd8.vertex",
    "23f70fe3863757dc.vertex",
    "25ebc92075b62822.vertex",
    "72c739b61097456d.vertex",
    "f841ad74ec6e7367.mesh",
    "5bd95fdec765c0d6.mesh",
    "6697dff15287e544.compute",
];

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShaderManifestEntry {
    pub sha256: String,
    pub bytes: u64,
    pub profile: Option<String>,
    pub opt: Option<String>,
    #[serde(default)]
    pub retired: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CutManifestEntry {
    pub sha256: String,
    pub bytes: u64,
}

/// Parsed representation of `shaders/shader-manifest.json`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ShaderManifest {
    pub schema_version: u32,
    pub compiled_count: usize,
    pub warning_count: usize,
    pub failed_count: usize,
    #[serde(default)]
    pub retired_shaders: Vec<String>,
    #[serde(default)]
    pub dxil: BTreeMap<String, ShaderManifestEntry>,
    #[serde(default)]
    pub cut_toggles: BTreeMap<String, BTreeMap<String, CutManifestEntry>>,
}

impl ShaderManifest {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let raw = fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        // Strip UTF-8 BOM if written by Windows PowerShell 5.1 Set-Content -Encoding UTF8
        let clean = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        serde_json::from_str(clean).map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Returns retired shader names found active in the manifest or dxil folder.
    pub fn detect_stale_retired(&self) -> Vec<String> {
        let mut stale = Vec::new();
        for name in self.dxil.keys() {
            let stem = name.strip_suffix(".dxil").unwrap_or(name);
            let stem = stem.rsplit('/').next().unwrap_or(stem);
            if RETIRED_SHADERS.contains(&stem) {
                stale.push(name.clone());
            }
        }
        stale
    }
}

/// Engine exit codes standardized from Kelvaroq (`docs/crash-reports.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EngineExitCode {
    Normal = 0,
    StartupError = 1,
    UnsupportedPc = 2,
    Crash = 3,
    DeviceRemoved = 4,
    Hang = 5,
    OutOfMemory = 6,
}

impl EngineExitCode {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error accessing {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse JSON config at {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("failed to serialize JSON config: {0}")]
    Serialize(#[from] serde_json::Error),
}

pub fn backup_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".bak");
    PathBuf::from(os)
}

/// Load `graphics.json`. If missing, returns defaults. If corrupt, preserves the bad file as `.bak`
/// before returning defaults so user data is never silently lost (VODKA #5043 pattern).
pub fn load_or_default(path: &Path) -> Result<(GraphicsConfig, Option<PathBuf>), ConfigError> {
    if !path.exists() {
        return Ok((GraphicsConfig::default(), None));
    }
    let raw = fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    match serde_json::from_str::<GraphicsConfig>(&raw) {
        Ok(cfg) => Ok((cfg, None)),
        Err(_) => {
            let bak = backup_path(path);
            let _ = fs::copy(path, &bak);
            Ok((GraphicsConfig::default(), Some(bak)))
        }
    }
}

/// Atomically save `graphics.json` after creating a `.bak` copy of the previous file when present.
pub fn save_atomic(path: &Path, cfg: &GraphicsConfig) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|source| ConfigError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
    }
    if path.exists() {
        let bak = backup_path(path);
        fs::copy(path, &bak).map_err(|source| ConfigError::Io { path: bak, source })?;
    }
    let json = serde_json::to_string_pretty(cfg)?;
    let tmp = {
        let mut os = path.as_os_str().to_os_string();
        os.push(".tmp");
        PathBuf::from(os)
    };
    fs::write(&tmp, json).map_err(|source| ConfigError::Io {
        path: tmp.clone(),
        source,
    })?;
    fs::rename(&tmp, path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_matches_phase1_decisions() {
        let cfg = GraphicsConfig::default();
        assert!(!cfg.gpu.indirect_guard);
        assert!(!cfg.gpu.vram_spill_allowed);
        assert!(!cfg.gpu.dstorage_store_zlib);
        assert!(cfg.frame_pacing.smooth_enabled);
        assert!(cfg.frame_pacing.waitable_timer);
        assert!(cfg.shaders.reject_stale_pack);
    }

    #[test]
    fn save_creates_bak_and_recovers_corrupt_file() {
        let dir = std::env::temp_dir().join(format!("darkvoid_cfg_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("graphics.json");

        let mut cfg = GraphicsConfig::default();
        cfg.frame_pacing.frame_rate_cap = 60;
        save_atomic(&path, &cfg).expect("first save");
        assert!(!backup_path(&path).exists());

        cfg.frame_pacing.frame_rate_cap = 120;
        save_atomic(&path, &cfg).expect("second save creates .bak");
        assert!(backup_path(&path).exists());

        let (loaded, bak) = load_or_default(&path).expect("reload");
        assert!(bak.is_none());
        assert_eq!(loaded.frame_pacing.frame_rate_cap, 120);

        fs::write(&path, "{ corrupt json").expect("corrupt write");
        let (fallback, backed_up) = load_or_default(&path).expect("recover corrupt");
        assert!(backed_up.is_some());
        assert_eq!(fallback.frame_pacing.frame_rate_cap, 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn manifest_detects_retired_shaders() {
        let json = r#"{
            "schema_version": 1,
            "compiled_count": 2,
            "warning_count": 0,
            "failed_count": 0,
            "retired_shaders": ["e732a8b4bea4c0dd.vertex"],
            "dxil": {
                "e732a8b4bea4c0dd.vertex.dxil": {"sha256": "abc", "bytes": 100, "retired": true},
                "002e93a6cc2aa355.compute.dxil": {"sha256": "def", "bytes": 200, "retired": false}
            },
            "cut_toggles": {}
        }"#;
        let m: ShaderManifest = serde_json::from_str(json).expect("parse manifest");
        assert_eq!(m.detect_stale_retired(), vec!["e732a8b4bea4c0dd.vertex.dxil"]);
    }
}
