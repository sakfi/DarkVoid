#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod deps;
mod discovery;
mod saves_import;
mod updater;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

const BUILD_DIGEST: &str = "7952987A";
const ENGINE_VERSION: &str = "Series X 1.0.2.1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherPaths {
    pub data_dir: String,
    pub saves_dir: String,
    pub shaders_dir: String,
    pub pipelines_dir: String,
    pub zlib_cache_dir: String,
    pub artwork_dir: String,
    pub mods_dir: String,
    pub logs_dir: String,
    pub runtime_dir: String,
    pub shader_manifest_path: String,
    pub fallback_sdk_dirs: Vec<String>,
}

impl Default for LauncherPaths {
    fn default() -> Self {
        let base = default_base_dir();
        let root = default_project_root(&base);
        let data = root.join("data");
        Self {
            data_dir: data.display().to_string(),
            saves_dir: data.join("save").display().to_string(),
            shaders_dir: data.join("shaders").display().to_string(),
            pipelines_dir: data.join("cache").join("pipelines").display().to_string(),
            zlib_cache_dir: data.join("cache").join("zlib").display().to_string(),
            artwork_dir: data.join("cache").join("artwork").display().to_string(),
            mods_dir: root.join("mods").display().to_string(),
            logs_dir: data.join("logs").display().to_string(),
            runtime_dir: base.display().to_string(),
            shader_manifest_path: data
                .join("shaders")
                .join("shader-manifest.json")
                .display()
                .to_string(),
            fallback_sdk_dirs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CoreQualityConfig {
    pub console_profile: String,
    pub quality_preset: String,
    pub upscaling_method: String,
    pub upscaling_mode: String,
    pub sharpness: u32,
    pub frame_gen_type: String,
    pub frame_gen_unlock: bool,
    pub nvidia_reflex: String,
    pub reflex_frame_warp: bool,
    pub texture_quality: String,
    pub draw_distance_scale: u32,
    pub crowd_traffic_density: u32,
    pub skip_intro: bool,
}

impl Default for CoreQualityConfig {
    fn default() -> Self {
        Self {
            console_profile: "series_s".into(),
            quality_preset: "balanced".into(),
            upscaling_method: "dlss".into(),
            upscaling_mode: "quality".into(),
            sharpness: 35,
            frame_gen_type: "off".into(),
            frame_gen_unlock: false,
            nvidia_reflex: "on".into(),
            reflex_frame_warp: false,
            texture_quality: "high".into(),
            draw_distance_scale: 100,
            crowd_traffic_density: 100,
            skip_intro: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NeuralRenderingConfig {
    pub enabled: bool,
    pub preset: String,
    pub strength: u32,
    pub temporal_stability: u32,
    pub lighting_reconstruction: u32,
    pub skin_detail: u32,
    pub foliage_detail: u32,
    pub reflection_boost: u32,
    pub sharpen: u32,
    pub color_fidelity: u32,
}

impl Default for NeuralRenderingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: "balanced".into(),
            strength: 50,
            temporal_stability: 60,
            lighting_reconstruction: 50,
            skin_detail: 40,
            foliage_detail: 40,
            reflection_boost: 50,
            sharpen: 25,
            color_fidelity: 70,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsConfig {
    pub schema_version: u32,
    pub core: CoreQualityConfig,
    pub neural_rendering: NeuralRenderingConfig,
    pub frame_pacing: FramePacingConfig,
    pub gpu: GpuConfig,
    pub shaders: ShaderConfig,
    pub diagnostics: DiagnosticsConfig,
    pub autoscaler: AutoScalerConfig,
}

impl Default for GraphicsConfig {
    fn default() -> Self {
        Self {
            schema_version: 2,
            core: CoreQualityConfig::default(),
            neural_rendering: NeuralRenderingConfig::default(),
            frame_pacing: FramePacingConfig::default(),
            gpu: GpuConfig::default(),
            shaders: ShaderConfig::default(),
            diagnostics: DiagnosticsConfig::default(),
            autoscaler: AutoScalerConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FramePacingConfig {
    pub smooth_enabled: bool,
    pub waitable_timer: bool,
    pub cap_mode: String,
    pub frame_rate_cap: u32,
}

impl Default for FramePacingConfig {
    fn default() -> Self {
        Self {
            smooth_enabled: true,
            waitable_timer: true,
            cap_mode: "displayed".into(),
            frame_rate_cap: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GpuConfig {
    pub indirect_guard: bool,
    pub vram_spill_allowed: bool,
    pub driver_cache_warm: String,
    pub dstorage_store_zlib: bool,
    pub queue_coalesce: bool,
}

impl Default for GpuConfig {
    fn default() -> Self {
        Self {
            indirect_guard: false,
            vram_spill_allowed: false,
            driver_cache_warm: "auto".into(),
            dstorage_store_zlib: false,
            queue_coalesce: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoScalerConfig {
    pub enabled: bool,
    pub target_fps: u32,
    pub min_render_scale_pct: u32,
    pub max_render_scale_pct: u32,
    pub hysteresis_frames: u32,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryEntry {
    pub id: String,
    pub title: String,
    pub publisher: String,
    pub title_id: String,
    pub version: String,
    pub exe_path: String,
    pub playtime_minutes: u64,
    pub last_played: String,
    pub last_played_epoch: u64,
    pub build_id: String,
    pub notes: String,
    pub missing_dlls: Vec<String>,
}

impl Default for LibraryEntry {
    fn default() -> Self {
        Self {
            id: "gta6-master".into(),
            title: "Grand Theft Auto VI".into(),
            publisher: "Rockstar Games".into(),
            title_id: BUILD_DIGEST.into(),
            version: "1.0.2.1".into(),
            exe_path: String::new(),
            playtime_minutes: 0,
            last_played: "Never".into(),
            last_played_epoch: 0,
            build_id: BUILD_DIGEST.into(),
            notes: "Scarlett Master Build".into(),
            missing_dlls: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryState {
    pub selected_id: String,
    pub sort_by: String,
    pub entries: Vec<LibraryEntry>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            selected_id: String::new(),
            sort_by: "recent".into(),
            entries: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WarmupState {
    pub status: String,
    pub mode: String,
    pub include_shaders: bool,
    pub include_pipelines: bool,
    pub include_world_prep: bool,
    pub shaders_ready: bool,
    pub pipelines_ready: bool,
    pub world_prep_ready: bool,
    pub world_prep_status: String,
    pub world_prep_percent: u8,
    pub build_digest: String,
    pub gpu_driver: String,
    pub translated: usize,
    pub cached: usize,
    pub pipelines_built: usize,
    pub missing_shaders: usize,
    pub elapsed_secs: f32,
    pub stage: String,
    pub error_detail: String,
    pub last_updated: String,
}

impl Default for WarmupState {
    fn default() -> Self {
        Self {
            status: "needs_warmup".into(),
            mode: "essential".into(),
            include_shaders: true,
            include_pipelines: true,
            include_world_prep: true,
            shaders_ready: false,
            pipelines_ready: false,
            world_prep_ready: false,
            world_prep_status: "Idle".into(),
            world_prep_percent: 0,
            build_digest: BUILD_DIGEST.into(),
            gpu_driver: "unknown".into(),
            translated: 0,
            cached: 0,
            pipelines_built: 0,
            missing_shaders: 0,
            elapsed_secs: 0.0,
            stage: "Needs Warm-up".into(),
            error_detail: String::new(),
            last_updated: "Never".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct HardwareInfo {
    pub gpu_name: String,
    pub vram_total_gb: f32,
    pub ram_total_gb: f32,
    pub rebar_status: String,
    pub driver_version: String,
    pub is_nvidia: bool,
    pub is_amd: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveEntry {
    pub name: String,
    pub size_bytes: u64,
    pub modified: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkspaceInfo {
    pub base_dir: String,
    pub root_dir: String,
    pub data_dir: String,
    pub saves_dir: String,
    pub shaders_dir: String,
    pub pipelines_dir: String,
    pub zlib_cache_dir: String,
    pub config_path: String,
    pub engine_present: bool,
    pub watch_present: bool,
    pub cli_present: bool,
    pub nvprofile_present: bool,
    pub shader_count: usize,
    pub cut_toggles_available: Vec<String>,
    pub detected_build: String,
    pub build_digest: String,
    pub launcher_version: String,
    pub default_game_exe: String,
    pub default_game_exists: bool,
}

fn silent_command(program: impl AsRef<Path>) -> Command {
    let mut cmd = Command::new(program.as_ref());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn default_base_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        return dir.to_path_buf();
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn default_project_root(base: &Path) -> PathBuf {
    if let Some(parent) = base.parent()
        && (parent.join("shaders").is_dir()
            || parent.join("Cargo.toml").is_file()
            || parent.join("scripts").is_dir())
    {
        return parent.to_path_buf();
    }
    base.to_path_buf()
}

fn paths_file_path() -> PathBuf {
    default_base_dir().join("paths.json")
}

fn load_paths() -> LauncherPaths {
    let defaults = LauncherPaths::default();
    let path = paths_file_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return defaults;
    };
    let Ok(mut p) = serde_json::from_str::<LauncherPaths>(&raw) else {
        return defaults;
    };
    let fill = |cur: &mut String, def: String| {
        if cur.trim().is_empty() {
            *cur = def;
        }
    };
    fill(&mut p.data_dir, defaults.data_dir);
    fill(&mut p.saves_dir, defaults.saves_dir);
    fill(&mut p.shaders_dir, defaults.shaders_dir);
    fill(&mut p.pipelines_dir, defaults.pipelines_dir);
    fill(&mut p.zlib_cache_dir, defaults.zlib_cache_dir);
    fill(&mut p.artwork_dir, defaults.artwork_dir);
    fill(&mut p.mods_dir, defaults.mods_dir);
    fill(&mut p.logs_dir, defaults.logs_dir);
    fill(&mut p.runtime_dir, defaults.runtime_dir);
    fill(&mut p.shader_manifest_path, defaults.shader_manifest_path);
    p
}

fn resolve_base_dir() -> PathBuf {
    PathBuf::from(load_paths().runtime_dir)
}

fn resolve_project_root() -> PathBuf {
    default_project_root(&default_base_dir())
}

fn data_dir() -> PathBuf {
    PathBuf::from(load_paths().data_dir)
}

fn saves_dir() -> PathBuf {
    PathBuf::from(load_paths().saves_dir)
}

fn data_shaders_dir() -> PathBuf {
    PathBuf::from(load_paths().shaders_dir)
}

fn pipelines_dir() -> PathBuf {
    PathBuf::from(load_paths().pipelines_dir)
}

fn zlib_cache_dir() -> PathBuf {
    PathBuf::from(load_paths().zlib_cache_dir)
}

fn artwork_dir() -> PathBuf {
    PathBuf::from(load_paths().artwork_dir)
}

fn mods_dir() -> PathBuf {
    PathBuf::from(load_paths().mods_dir)
}

fn logs_dir() -> PathBuf {
    PathBuf::from(load_paths().logs_dir)
}

fn ensure_shader_manifest_at(target_dir: &Path) -> PathBuf {
    let dest = target_dir.join("shader-manifest.json");
    if dest.is_file() {
        return dest;
    }
    let _ = fs::create_dir_all(target_dir);
    let base = default_base_dir();
    let root = default_project_root(&base);
    let candidates = [
        root.join("shaders").join("shader-manifest.json"),
        base.join("shaders").join("shader-manifest.json"),
        PathBuf::from(load_paths().runtime_dir)
            .join("shaders")
            .join("shader-manifest.json"),
    ];
    for c in candidates {
        if c.is_file() && fs::copy(&c, &dest).is_ok() {
            return dest;
        }
    }
    // Auto-generate minimal manifest from real .dxil files present in target_dir or runtime shader-replace
    let mut dxil_map = serde_json::Map::new();
    let search_dirs = [
        target_dir.to_path_buf(),
        PathBuf::from(load_paths().runtime_dir).join("shader-replace"),
        base.join("shader-replace"),
    ];
    for sdir in search_dirs {
        let mut stack = vec![sdir];
        while let Some(curr) = stack.pop() {
            let Ok(rd) = fs::read_dir(&curr) else { continue };
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("dxil"))
                {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if dxil_map.contains_key(&name) {
                        continue;
                    }
                    let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    let sha = deps::sha256_file(&p).unwrap_or_default();
                    dxil_map.insert(
                        name,
                        serde_json::json!({ "sha256": sha, "bytes": bytes }),
                    );
                }
            }
        }
    }
    if !dxil_map.is_empty() {
        let count = dxil_map.len();
        let manifest = serde_json::json!({
            "schema_version": 1,
            "compiled_count": count,
            "warning_count": 0,
            "failed_count": 0,
            "retired_shaders": [],
            "dxil": dxil_map,
        });
        let _ = fs::write(
            &dest,
            serde_json::to_string_pretty(&manifest).unwrap_or_default(),
        );
    }
    dest
}

fn shader_manifest_file() -> PathBuf {
    let p = load_paths();
    let custom = PathBuf::from(&p.shader_manifest_path);
    if custom.is_file() {
        return custom;
    }
    ensure_shader_manifest_at(Path::new(&p.shaders_dir))
}

fn config_file_path() -> PathBuf {
    resolve_base_dir().join("graphics.json")
}

fn library_file_path() -> PathBuf {
    data_dir().join("library.json")
}

fn warmup_file_path() -> PathBuf {
    data_dir().join("warmup-state.json")
}

fn ensure_portable_dirs() {
    for dir in [
        data_dir(),
        saves_dir(),
        data_shaders_dir(),
        data_shaders_dir().join("shader-replace"),
        data_shaders_dir().join("cut"),
        pipelines_dir(),
        zlib_cache_dir(),
        artwork_dir(),
        logs_dir(),
    ] {
        let _ = fs::create_dir_all(dir);
    }
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn run_capture(program: &Path, args: &[&str]) -> String {
    if !program.is_file() {
        return format!("error: binary not found at {}", program.display());
    }
    match silent_command(program).args(args).output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if !stdout.is_empty() && !stderr.is_empty() {
                format!("{stdout}\n{stderr}")
            } else if !stdout.is_empty() {
                stdout
            } else if !stderr.is_empty() {
                stderr
            } else {
                format!("exit {}", out.status.code().unwrap_or(0))
            }
        }
        Err(err) => format!("error launching {}: {err}", program.display()),
    }
}

#[cfg(windows)]
fn query_system_ram_gb() -> f32 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok != 0 {
        (status.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0)) as f32
    } else {
        32.0
    }
}

#[cfg(not(windows))]
fn query_system_ram_gb() -> f32 {
    32.0
}

fn query_gpu_info() -> HardwareInfo {
    let ram_total_gb = (query_system_ram_gb() * 10.0).round() / 10.0;
    let mut gpu_name = "Unknown GPU".to_string();
    let mut vram_total_gb = 8.0_f32;
    let mut driver_version = "unknown".to_string();
    let mut rebar_status = "Auto".to_string();

    if let Ok(out) = silent_command("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,driver_version",
            "--format=csv,noheader,nounits",
        ])
        .output()
        && out.status.success()
    {
        let line = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
        if parts.len() >= 3 {
            gpu_name = parts[0].to_string();
            if let Ok(mb) = parts[1].parse::<f32>() {
                vram_total_gb = ((mb / 1024.0) * 10.0).round() / 10.0;
            }
            driver_version = parts[2].to_string();
            rebar_status = if vram_total_gb >= 10.0 {
                "Supported".into()
            } else {
                "Check BIOS".into()
            };
        }
    }

    if gpu_name == "Unknown GPU" {
        if let Ok(out) = silent_command("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Get-CimInstance Win32_VideoController | Select-Object -First 1 -ExpandProperty Name",
            ])
            .output()
            && out.status.success()
        {
            let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !name.is_empty() {
                gpu_name = name;
            }
        }
    }

    let lower = gpu_name.to_lowercase();
    let is_nvidia = lower.contains("nvidia") || lower.contains("rtx") || lower.contains("gtx");
    let is_amd = lower.contains("amd") || lower.contains("radeon");

    HardwareInfo {
        gpu_name,
        vram_total_gb,
        ram_total_gb,
        rebar_status,
        driver_version,
        is_nvidia,
        is_amd,
    }
}

fn read_shader_manifest_stats() -> (usize, Vec<String>) {
    let manifest_path = shader_manifest_file();
    let mut shader_count = 0usize;
    let mut cut_toggles_available = Vec::new();
    if let Ok(raw) = fs::read_to_string(&manifest_path) {
        let clean = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(clean) {
            if let Some(c) = val.get("compiled_count").and_then(|v| v.as_u64()) {
                shader_count = c as usize;
            } else if let Some(obj) = val.get("dxil").and_then(|v| v.as_object()) {
                shader_count = obj.len();
            }
            if let Some(cuts) = val.get("cut_toggles").and_then(|v| v.as_object()) {
                cut_toggles_available = cuts.keys().cloned().collect();
            }
        }
    }
    if cut_toggles_available.is_empty() {
        cut_toggles_available = vec![
            "DECAL_QUAD_PROJECTION".into(),
            "SHADOW_ATLAS_ORDER".into(),
            "SHADOW_LOOPS".into(),
            "WIDE_TILES".into(),
        ];
    }
    (shader_count, cut_toggles_available)
}

#[tauri::command]
fn get_workspace_info() -> WorkspaceInfo {
    ensure_portable_dirs();
    let base = resolve_base_dir();
    let root = resolve_project_root();
    let (shader_count, cut_toggles_available) = read_shader_manifest_stats();
    WorkspaceInfo {
        base_dir: base.display().to_string(),
        root_dir: root.display().to_string(),
        data_dir: data_dir().display().to_string(),
        saves_dir: saves_dir().display().to_string(),
        shaders_dir: data_shaders_dir().display().to_string(),
        pipelines_dir: pipelines_dir().display().to_string(),
        zlib_cache_dir: zlib_cache_dir().display().to_string(),
        config_path: config_file_path().display().to_string(),
        engine_present: base.join("darkvoid-engine.exe").is_file(),
        watch_present: base.join("darkvoid-watch.exe").is_file(),
        cli_present: base.join("darkvoid-cli.exe").is_file(),
        nvprofile_present: base.join("darkvoid-nvprofile.exe").is_file(),
        shader_count,
        cut_toggles_available,
        detected_build: format!("{ENGINE_VERSION} · {BUILD_DIGEST}"),
        build_digest: BUILD_DIGEST.into(),
        launcher_version: format!("DarkVoid v{}", env!("CARGO_PKG_VERSION")),
        default_game_exe: String::new(),
        default_game_exists: false,
    }
}

#[tauri::command]
fn detect_hardware() -> HardwareInfo {
    query_gpu_info()
}

#[tauri::command]
fn load_graphics_config() -> GraphicsConfig {
    let path = config_file_path();
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(cfg) = serde_json::from_str::<GraphicsConfig>(&raw)
    {
        return cfg;
    }
    GraphicsConfig::default()
}

#[tauri::command]
fn save_graphics_config(cfg: GraphicsConfig) -> Result<String, String> {
    let path = config_file_path();
    if path.exists() {
        let bak = PathBuf::from(format!("{}.bak", path.display()));
        let _ = fs::copy(&path, &bak);
    }
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(format!("Saved {}", path.display()))
}

#[tauri::command]
fn auto_optimize_config(mut cfg: GraphicsConfig) -> (GraphicsConfig, String) {
    let hw = query_gpu_info();
    let (console_profile, quality_preset, mode, tex, draw_dist, density, fg) =
        if hw.vram_total_gb >= 15.0 && hw.ram_total_gb >= 24.0 {
            ("series_x", "ultra", "quality", "ultra", 120, 120, "auto")
        } else if hw.vram_total_gb >= 10.0 {
            ("series_x", "balanced", "quality", "high", 100, 100, "off")
        } else if hw.vram_total_gb >= 7.5 {
            ("series_s", "balanced", "balanced", "medium", 90, 90, "off")
        } else {
            ("series_s", "performance", "performance", "low", 75, 75, "off")
        };

    let upscaler = if hw.is_nvidia {
        "dlss"
    } else if hw.is_amd {
        "fsr"
    } else {
        "xess"
    };

    cfg.core = CoreQualityConfig {
        console_profile: console_profile.into(),
        quality_preset: quality_preset.into(),
        upscaling_method: upscaler.into(),
        upscaling_mode: mode.into(),
        sharpness: 35,
        frame_gen_type: fg.into(),
        frame_gen_unlock: hw.is_nvidia && hw.vram_total_gb >= 10.0,
        nvidia_reflex: if hw.is_nvidia { "on+boost".into() } else { "off".into() },
        reflex_frame_warp: false,
        texture_quality: tex.into(),
        draw_distance_scale: draw_dist,
        crowd_traffic_density: density,
        skip_intro: cfg.core.skip_intro,
    };
    cfg.gpu.indirect_guard = false;
    cfg.gpu.vram_spill_allowed = false;
    cfg.frame_pacing.smooth_enabled = true;
    cfg.frame_pacing.waitable_timer = true;

    let summary = format!(
        "Optimized for {} ({:.1} GB VRAM · {:.1} GB RAM): {} · {} · {} {}",
        hw.gpu_name,
        hw.vram_total_gb,
        hw.ram_total_gb,
        quality_preset,
        console_profile.replace('_', " "),
        upscaler.to_uppercase(),
        mode
    );
    (cfg, summary)
}

fn is_raw_exe_stem(title: &str, exe_path: &str) -> bool {
    let stem = Path::new(exe_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    !stem.is_empty() && title.trim().eq_ignore_ascii_case(stem)
}

fn deduplicate_and_enrich_library(mut state: LibraryState) -> (LibraryState, bool) {
    let art_root = artwork_dir();
    let mut changed = false;
    let mut merged: Vec<LibraryEntry> = Vec::new();

    for mut entry in state.entries.drain(..) {
        if let Ok(info) = discovery::discover_game_at(Path::new(&entry.exe_path), &art_root) {
            if entry.title != info.title && (entry.title.is_empty() || is_raw_exe_stem(&entry.title, &entry.exe_path)) {
                entry.title = info.title;
                changed = true;
            }
            if entry.publisher.is_empty() && !info.publisher.is_empty() {
                entry.publisher = info.publisher;
                changed = true;
            }
            if (entry.title_id.is_empty() || entry.title_id == "CUSTOM" || entry.title_id == "UNKNOWN")
                && !info.title_id.is_empty()
            {
                entry.title_id = info.title_id.clone();
                changed = true;
            }
            if entry.build_id == "CUSTOM" || entry.build_id.is_empty() {
                entry.build_id = info.title_id;
                changed = true;
            }
            if entry.version.is_empty() && !info.version.is_empty() {
                entry.version = info.version;
                changed = true;
            }
            if entry.exe_path != info.exe_path {
                entry.exe_path = info.exe_path;
                changed = true;
            }
            if entry.missing_dlls != info.missing_dlls {
                entry.missing_dlls = info.missing_dlls;
                changed = true;
            }
        }

        let exe_key = discovery::canonical_exe_key(&entry.exe_path);
        let tid_key = entry.title_id.trim().to_ascii_uppercase();
        let has_real_tid = !tid_key.is_empty() && tid_key != "CUSTOM" && tid_key != "UNKNOWN";

        if let Some(existing) = merged.iter_mut().find(|m| {
            discovery::canonical_exe_key(&m.exe_path) == exe_key
                || (has_real_tid && m.title_id.trim().to_ascii_uppercase() == tid_key)
        }) {
            changed = true;
            existing.playtime_minutes = existing.playtime_minutes.max(entry.playtime_minutes);
            if entry.last_played_epoch > existing.last_played_epoch {
                existing.last_played_epoch = entry.last_played_epoch;
                existing.last_played = entry.last_played;
            }
            if is_raw_exe_stem(&existing.title, &existing.exe_path) && !is_raw_exe_stem(&entry.title, &entry.exe_path) {
                existing.title = entry.title;
            }
            if existing.title_id.is_empty() || existing.title_id == "CUSTOM" {
                existing.title_id = entry.title_id;
            }
            if existing.version.is_empty() {
                existing.version = entry.version;
            }
            if existing.publisher.is_empty() {
                existing.publisher = entry.publisher;
            }
            if state.selected_id == entry.id {
                state.selected_id = existing.id.clone();
            }
        } else {
            merged.push(entry);
        }
    }

    state.entries = merged;
    if !state.selected_id.is_empty() && !state.entries.iter().any(|e| e.id == state.selected_id) {
        state.selected_id.clear();
        changed = true;
    }
    (state, changed)
}

#[tauri::command]
fn load_library() -> LibraryState {
    ensure_portable_dirs();
    let path = library_file_path();
    let raw_state = if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(state) = serde_json::from_str::<LibraryState>(&raw)
    {
        state
    } else {
        LibraryState::default()
    };
    let (clean, changed) = deduplicate_and_enrich_library(raw_state);
    if changed || !path.is_file() {
        let _ = save_library(clean.clone());
    }
    clean
}

#[tauri::command]
fn add_game_folder(folder_path: String) -> Result<(LibraryState, discovery::DiscoveredGame), String> {
    ensure_portable_dirs();
    let info = discovery::discover_game_at(Path::new(&folder_path), &artwork_dir())?;
    let mut state = load_library();
    let exe_key = discovery::canonical_exe_key(&info.exe_path);
    let tid_key = info.title_id.trim().to_ascii_uppercase();
    let has_real_tid = !tid_key.is_empty() && tid_key != "CUSTOM" && tid_key != "UNKNOWN";

    if let Some(existing) = state.entries.iter_mut().find(|e| {
        discovery::canonical_exe_key(&e.exe_path) == exe_key
            || (has_real_tid && e.title_id.trim().to_ascii_uppercase() == tid_key)
    }) {
        existing.title = info.title.clone();
        existing.publisher = info.publisher.clone();
        existing.title_id = info.title_id.clone();
        existing.build_id = info.title_id.clone();
        existing.version = info.version.clone();
        existing.exe_path = info.exe_path.clone();
        existing.missing_dlls = info.missing_dlls.clone();
        state.selected_id = existing.id.clone();
    } else {
        let id = if has_real_tid {
            format!("title-{}", tid_key.to_ascii_lowercase())
        } else {
            format!("game-{}", now_epoch())
        };
        state.entries.push(LibraryEntry {
            id: id.clone(),
            title: info.title.clone(),
            publisher: info.publisher.clone(),
            title_id: info.title_id.clone(),
            version: info.version.clone(),
            exe_path: info.exe_path.clone(),
            playtime_minutes: 0,
            last_played: "Never".into(),
            last_played_epoch: 0,
            build_id: info.title_id.clone(),
            notes: if info.version.is_empty() {
                "Discovered game folder".into()
            } else {
                format!("Version {}", info.version)
            },
            missing_dlls: info.missing_dlls.clone(),
        });
        state.selected_id = id;
    }

    let (clean, _) = deduplicate_and_enrich_library(state);
    save_library(clean.clone())?;
    Ok((clean, info))
}

#[tauri::command]
fn get_artwork_data(title_id: String) -> discovery::ArtworkPayload {
    ensure_portable_dirs();
    discovery::load_artwork_payload(&artwork_dir(), &title_id)
}

#[tauri::command]
fn save_library(state: LibraryState) -> Result<String, String> {
    ensure_portable_dirs();
    let path = library_file_path();
    let json = serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok("Library saved".into())
}

fn copy_dir_count(src: &Path, dst: &Path) -> usize {
    if !src.is_dir() {
        return 0;
    }
    let _ = fs::create_dir_all(dst);
    let mut count = 0usize;
    let Ok(rd) = fs::read_dir(src) else {
        return 0;
    };
    for entry in rd.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            count += copy_dir_count(&from, &to);
        } else if from.is_file() {
            let need_copy = match (fs::metadata(&from), fs::metadata(&to)) {
                (Ok(fm), Ok(tm)) => fm.len() != tm.len(),
                (Ok(_), Err(_)) => true,
                _ => false,
            };
            if !need_copy || fs::copy(&from, &to).is_ok() {
                count += 1;
            }
        }
    }
    count
}

fn count_files_recursive(dir: &Path) -> usize {
    let mut count = 0usize;
    let Ok(rd) = fs::read_dir(dir) else {
        return 0;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            count += count_files_recursive(&p);
        } else if p.is_file() {
            count += 1;
        }
    }
    count
}

fn reconcile_warmup_state(state: &mut WarmupState, hw: &HardwareInfo) {
    let digest_ok = state.build_digest == BUILD_DIGEST;
    let driver_ok = hw.driver_version == "unknown" || state.gpu_driver == hw.driver_version;
    if state.status == "error" {
        return;
    }
    if state.shaders_ready && state.pipelines_ready && state.translated > 0 && digest_ok && driver_ok {
        state.status = "warmed".into();
        if state.stage.is_empty() || state.stage == "Needs Warm-up" {
            state.stage = "Ready — Shaders & Pipelines warmed".into();
        }
    } else {
        state.status = "needs_warmup".into();
        if !digest_ok {
            state.stage = format!("Build digest changed — re-run Warm-up ({BUILD_DIGEST})");
        } else if !driver_ok {
            state.stage = format!("GPU driver changed ({}) — re-run Warm-up", hw.driver_version);
        } else if state.stage.starts_with("Ready") {
            state.stage = "Needs Warm-up".into();
        }
    }
}

fn write_warmup_log(text: &str) {
    let _ = fs::create_dir_all(logs_dir());
    let _ = fs::write(logs_dir().join("warmup.log"), text);
}

#[tauri::command]
fn get_warmup_status() -> WarmupState {
    ensure_portable_dirs();
    let hw = query_gpu_info();
    let path = warmup_file_path();
    let mut state = if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(s) = serde_json::from_str::<WarmupState>(&raw)
    {
        s
    } else {
        WarmupState {
            gpu_driver: hw.driver_version.clone(),
            ..WarmupState::default()
        }
    };
    reconcile_warmup_state(&mut state, &hw);
    state
}

#[tauri::command]
fn run_warmup(
    app: tauri::AppHandle,
    mode: String,
    include_shaders: bool,
    include_pipelines: bool,
    include_world_prep: Option<bool>,
) -> WarmupState {
    let include_world_prep = include_world_prep.unwrap_or(true);
    let hw = query_gpu_info();
    let initial = WarmupState {
        status: "running".into(),
        mode: mode.clone(),
        include_shaders,
        include_pipelines,
        include_world_prep,
        build_digest: BUILD_DIGEST.into(),
        gpu_driver: hw.driver_version,
        stage: "Starting warm-up in background…".into(),
        world_prep_status: if include_world_prep { "Pending".into() } else { "Skipped".into() },
        last_updated: "Running…".into(),
        ..WarmupState::default()
    };
    let app_bg = app.clone();
    std::thread::spawn(move || {
        run_warmup_worker(app_bg, mode, include_shaders, include_pipelines, include_world_prep);
    });
    initial
}

fn run_warmup_worker(
    app: tauri::AppHandle,
    mode: String,
    include_shaders: bool,
    include_pipelines: bool,
    include_world_prep: bool,
) -> WarmupState {
    use tauri::Emitter;
    ensure_portable_dirs();
    let start = std::time::Instant::now();
    let hw = query_gpu_info();
    let base = resolve_base_dir();
    let root = resolve_project_root();
    let target_shaders = data_shaders_dir();
    let target_pipelines = pipelines_dir();
    let manifest_path = shader_manifest_file();
    let mut log_lines = vec![
        format!("DarkVoid Warm-up started (mode={mode})"),
        format!("Shaders target: {}", target_shaders.display()),
        format!("Pipelines target: {}", target_pipelines.display()),
        format!("Manifest: {}", manifest_path.display()),
    ];

    let mut emit_state = WarmupState {
        status: "running".into(),
        mode: mode.clone(),
        include_shaders,
        include_pipelines,
        include_world_prep,
        build_digest: BUILD_DIGEST.into(),
        gpu_driver: hw.driver_version.clone(),
        translated: 0,
        cached: 0,
        pipelines_built: 0,
        world_prep_status: "Running…".into(),
        world_prep_percent: 0,
        stage: "Validating shader pack…".into(),
        last_updated: "Running…".into(),
        ..WarmupState::default()
    };
    let _ = app.emit("warmup-progress", emit_state.clone());

    let mut translated = 0usize;
    let mut cached = 0usize;
    let missing_shaders = 0usize;
    let mut shaders_ok = !include_shaders;
    let mut error_detail = String::new();

    if include_shaders {
        // 1. Copy real shader-replace / dxil / cut files into <DarkVoidRoot>\data\shaders
        let src_replace = base.join("shader-replace");
        let root_dxil = root.join("shaders").join("dxil");
        let root_cut = root.join("shaders").join("cut");
        let target_replace = target_shaders.join("shader-replace");

        let mut synced = 0usize;
        if src_replace.is_dir() {
            synced += copy_dir_count(&src_replace, &target_replace);
        }
        if root_dxil.is_dir() {
            synced += copy_dir_count(&root_dxil, &target_shaders.join("dxil"));
        }
        if mode == "complete" && root_cut.is_dir() {
            synced += copy_dir_count(&root_cut, &target_shaders.join("cut"));
        }
        cached = count_files_recursive(&target_shaders);
        log_lines.push(format!("[warmup] Synced {synced} shader file(s); total cached on disk={cached}"));

        // Determine the best real LARP_SHADER_REPLACE directory
        let shader_replace_arg = if target_replace.is_dir() {
            target_replace.clone()
        } else if src_replace.is_dir() {
            src_replace.clone()
        } else {
            target_replace.clone()
        };

        // 2. Run REAL two-stage shader translation & D3D12 PSO pipeline preparation via darkvoid-engine --prepare
        let (manifest_count, _) = read_shader_manifest_stats();
        let engine = base.join("darkvoid-engine.exe");
        let selected_game_exe = {
            let lib = load_library();
            lib.entries
                .iter()
                .find(|e| e.id == lib.selected_id)
                .map(|e| e.exe_path.clone())
                .unwrap_or_default()
        };
        if !engine.is_file() {
            error_detail = format!("darkvoid-engine.exe not found at {}", engine.display());
            log_lines.push(format!("[warmup] ERROR: {error_detail}"));
        } else if !manifest_path.is_file() {
            error_detail = format!("shader-manifest.json not found at {}", manifest_path.display());
            log_lines.push(format!("[warmup] ERROR: {error_detail}"));
        } else if !shader_replace_arg.is_dir() {
            error_detail = format!(
                "shader-replace folder missing at {} (reinstall portable package with shader-replace or set Shaders Folder in System → Storage & Locations)",
                shader_replace_arg.display()
            );
            log_lines.push(format!("[warmup] ERROR: {error_detail}"));
        } else if !selected_game_exe.is_empty() && Path::new(&selected_game_exe).is_file() {
            use std::io::{BufRead, BufReader};
            use std::process::Stdio;
            let prep_mode = match (mode.as_str(), include_pipelines) {
                (_, false) => "fast",
                ("complete", true) => "full",
                _ => "balanced",
            };
            let mut cmd = silent_command(&engine);
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
            let prepare_jobs = std::thread::available_parallelism()
                .ok()
                .map(|n| n.get().saturating_sub(2).max(1))
                .unwrap_or(2);
            cmd.current_dir(&base)
                .env("LARP_DATA_DIR", saves_dir())
                .env("LARP_CACHE_DIR", &target_pipelines)
                .env("LARP_SHADER_REPLACE", &shader_replace_arg)
                .env("DARKVOID_SHADER_DIR", &target_shaders)
                .env("DARKVOID_ZLIB_CACHE_DIR", zlib_cache_dir())
                .args([
                    "--config",
                    &config_file_path().display().to_string(),
                    "--shader-manifest",
                    &manifest_path.display().to_string(),
                    "--prepare",
                    "--prepare-mode",
                    prep_mode,
                    "--prepare-jobs",
                    &prepare_jobs.to_string(),
                    "--game-exe",
                    &selected_game_exe,
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            emit_state.stage = format!("Running engine --prepare ({prep_mode}, {prepare_jobs} threads)…");
            let _ = app.emit("warmup-progress", emit_state.clone());

            match cmd.spawn() {
                Ok(mut child) => {
                    let mut last_emit = std::time::Instant::now();
                    if let Some(stdout) = child.stdout.take() {
                        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                            if log_lines.len() >= 2000 {
                                log_lines.remove(0);
                            }
                            log_lines.push(format!("[warmup] {line}"));
                            // Parse real PROGRESS done/total lines emitted by translate::prepare
                            if let Some(rest) = line.strip_prefix("PROGRESS ") {
                                let done_str = rest.split('/').next().unwrap_or("");
                                if let Ok(v) = done_str.trim().parse::<usize>() {
                                    translated = translated.max(v);
                                }
                            } else if let Some(pos) = line.find("translated") {
                                let num: String = line[pos..]
                                    .chars()
                                    .skip_while(|c| !c.is_ascii_digit())
                                    .take_while(|c| c.is_ascii_digit())
                                    .collect();
                                if let Ok(v) = num.parse::<usize>() {
                                    translated = translated.max(v);
                                }
                            }
                            emit_state.translated = translated;
                            emit_state.cached = cached;
                            emit_state.elapsed_secs = (start.elapsed().as_secs_f32() * 100.0).round() / 100.0;
                            emit_state.stage = line.chars().take(96).collect();
                            // Throttle WebView2 progress emits to ~100 ms so UI stays responsive
                            if last_emit.elapsed() >= std::time::Duration::from_millis(100) {
                                let _ = app.emit("warmup-progress", emit_state.clone());
                                last_emit = std::time::Instant::now();
                            }
                        }
                    }
                    let mut last_err = String::new();
                    if let Some(stderr) = child.stderr.take() {
                        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                            let trimmed = line.trim();
                            if !trimmed.is_empty() {
                                last_err = trimmed.to_string();
                            }
                            log_lines.push(format!("[warmup] stderr: {line}"));
                        }
                    }
                    let status = child.wait();
                    let exit_code = status.as_ref().ok().and_then(|s| s.code()).unwrap_or(-1);
                    let ok = exit_code == 0;
                    if translated == 0 && ok {
                        translated = manifest_count;
                    }
                    if ok && translated > 0 {
                        shaders_ok = true;
                    } else if !last_err.is_empty() {
                        error_detail = format!("Exit code {exit_code}: {last_err}");
                    } else {
                        error_detail = format!("Engine --prepare exited with code {exit_code}");
                    }
                }
                Err(e) => {
                    error_detail = format!("Failed to spawn darkvoid-engine.exe --prepare: {e}");
                    log_lines.push(format!("[warmup] ERROR: {error_detail}"));
                }
            }
        } else {
            // No game exe selected yet — validate manifest & shader-replace pack cleanly via --dry-run
            let out = silent_command(&engine)
                .current_dir(&base)
                .env("LARP_DATA_DIR", saves_dir())
                .env("LARP_CACHE_DIR", &target_pipelines)
                .env("DARKVOID_SHADER_DIR", &target_shaders)
                .args([
                    "--config",
                    &config_file_path().display().to_string(),
                    "--shader-manifest",
                    &manifest_path.display().to_string(),
                    "--dry-run",
                ])
                .output();
            match out {
                Ok(res) => {
                    let stdout = String::from_utf8_lossy(&res.stdout).trim().to_string();
                    log_lines.push(format!("engine exit={:?}: {stdout}", res.status.code()));
                    if let Some(pos) = stdout.find("dxil=") {
                        let digits: String = stdout[pos + 5..]
                            .chars()
                            .take_while(|c| c.is_ascii_digit())
                            .collect();
                        translated = digits.parse::<usize>().unwrap_or(manifest_count);
                    } else {
                        translated = manifest_count;
                    }
                    if res.status.success() && translated > 0 {
                        shaders_ok = true;
                    } else {
                        error_detail = "Shader manifest verification failed".into();
                    }
                }
                Err(e) => {
                    error_detail = format!("Failed to invoke darkvoid-engine.exe: {e}");
                    log_lines.push(format!("ERROR: {error_detail}"));
                }
            }
        }
    }

    let mut pipelines_built = 0usize;
    let mut pipelines_ok = !include_pipelines;
    let mut world_prep_ok = !include_world_prep;
    let mut world_prep_status = if include_world_prep {
        "Pending".to_string()
    } else {
        "Skipped".to_string()
    };
    let mut world_prep_percent = 0u8;

    if include_pipelines && error_detail.is_empty() {
        let _ = fs::create_dir_all(&target_pipelines);
        // Count REAL files inside pipelines cache (never fabricate a 4800/1850 number)
        let existing_pso = count_files_recursive(&target_pipelines);
        let manifest_marker = target_pipelines.join("pso-warmup.manifest.json");
        let payload = serde_json::json!({
            "build_digest": BUILD_DIGEST,
            "gpu_driver": hw.driver_version,
            "mode": mode,
            "shaders_translated": translated,
            "shaders_cached": cached,
            "existing_pso_files": existing_pso,
            "updated_epoch": now_epoch(),
        });
        if fs::write(&manifest_marker, payload.to_string()).is_ok() {
            pipelines_built = existing_pso;
            pipelines_ok = shaders_ok;
            log_lines.push(format!(
                "Pipeline cache directory verified: {existing_pso} real cached file(s)"
            ));
        } else {
            error_detail = format!("Could not write pipeline manifest to {}", target_pipelines.display());
            log_lines.push(format!("ERROR: {error_detail}"));
        }
    }

    if include_world_prep && error_detail.is_empty() {
        let engine = base.join("darkvoid-engine.exe");
        let stop_arg = if mode == "complete" { "world" } else { "menu" };
        emit_state.stage = format!("Stage 2 (Kelvaroq): World Preparation ({stop_arg})…");
        let _ = app.emit("warmup-progress", emit_state.clone());

        let out = silent_command(&engine)
            .current_dir(&base)
            .env("LARP_DATA_DIR", saves_dir())
            .env("LARP_CACHE_DIR", &target_pipelines)
            .env("DARKVOID_SHADER_DIR", &target_shaders)
            .args([
                "--config",
                &config_file_path().display().to_string(),
                "--shader-manifest",
                &manifest_path.display().to_string(),
                "--world-prep",
                "--world-prep-stop",
                stop_arg,
            ])
            .output();
        match out {
            Ok(res) => {
                let stdout = String::from_utf8_lossy(&res.stdout).to_string();
                for line in stdout.lines() {
                    log_lines.push(line.to_string());
                    if let Some(json_str) = line.strip_prefix("WORLD_PREP_PROGRESS=")
                        && let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str)
                    {
                        if let Some(b) = val.get("blobs_cached").and_then(|v| v.as_u64()) {
                            pipelines_built = pipelines_built.max(b as usize);
                        }
                        if let Some(pct) = val.get("world_prep_percent").and_then(|v| v.as_u64()) {
                            world_prep_percent = pct.min(100) as u8;
                        }
                        if let Some(st) = val.get("world_prep_status").and_then(|v| v.as_str()) {
                            world_prep_status = st.to_string();
                        }
                    }
                }
                if res.status.success() {
                    world_prep_ok = true;
                } else {
                    error_detail = format!("World prep exited with {:?}", res.status.code());
                }
            }
            Err(e) => {
                error_detail = format!("Failed to invoke --world-prep: {e}");
                log_lines.push(format!("ERROR: {error_detail}"));
            }
        }
    }

    let (translated, cached, pipelines_built) = if !error_detail.is_empty() {
        (0, 0, 0)
    } else {
        (translated, cached, pipelines_built)
    };
    let elapsed_secs = ((start.elapsed().as_secs_f32() * 100.0).round() / 100.0).max(0.01);
    let mut state = WarmupState {
        status: if !error_detail.is_empty() {
            "error".into()
        } else if include_shaders && include_pipelines && shaders_ok && pipelines_ok && world_prep_ok && translated > 0 {
            "warmed".into()
        } else {
            "needs_warmup".into()
        },
        mode,
        include_shaders,
        include_pipelines,
        include_world_prep,
        shaders_ready: include_shaders && shaders_ok,
        pipelines_ready: include_pipelines && pipelines_ok,
        world_prep_ready: include_world_prep && world_prep_ok,
        world_prep_status,
        world_prep_percent,
        build_digest: BUILD_DIGEST.into(),
        gpu_driver: hw.driver_version.clone(),
        translated,
        cached,
        pipelines_built,
        missing_shaders,
        elapsed_secs,
        stage: if !error_detail.is_empty() {
            format!("Error — {error_detail}")
        } else if include_shaders && include_pipelines && shaders_ok && pipelines_ok && world_prep_ok && translated > 0 {
            "Ready — Stage 1 (VODKA Shaders) & Stage 2 (Kelvaroq Pipelines/World Prep)".into()
        } else {
            "Partial warm-up — enable Shaders, Pipelines & World Prep".into()
        },
        error_detail,
        last_updated: "Just now".into(),
    };
    reconcile_warmup_state(&mut state, &hw);
    log_lines.push(format!(
        "Result: status={}, translated={}, cached={}, pipelines_built={}, elapsed={:.2}s",
        state.status, state.translated, state.cached, state.pipelines_built, state.elapsed_secs
    ));
    write_warmup_log(&log_lines.join("\n"));

    let _ = fs::write(
        warmup_file_path(),
        serde_json::to_string_pretty(&state).unwrap_or_default(),
    );
    emit_state = state.clone();
    let _ = app.emit("warmup-progress", emit_state);
    state
}

#[tauri::command]
fn verify_warmup() -> WarmupState {
    let mut state = get_warmup_status();
    let hw = query_gpu_info();
    let cached_real = count_files_recursive(&data_shaders_dir());
    let pso_real = count_files_recursive(&pipelines_dir());
    let marker_ok = pipelines_dir().join("pso-warmup.manifest.json").is_file();
    let (manifest_count, _) = read_shader_manifest_stats();
    state.cached = cached_real;
    state.pipelines_built = pso_real.saturating_sub(if marker_ok { 1 } else { 0 });
    state.translated = if state.shaders_ready { manifest_count } else { 0 };
    state.shaders_ready = cached_real > 0 && manifest_count > 0 && state.build_digest == BUILD_DIGEST;
    state.pipelines_ready = marker_ok && state.build_digest == BUILD_DIGEST && (hw.driver_version == "unknown" || state.gpu_driver == hw.driver_version);
    state.error_detail.clear();
    reconcile_warmup_state(&mut state, &hw);
    if state.status == "warmed" {
        state.stage = "Verified — Digest & Driver Match".into();
    }
    let _ = fs::write(
        warmup_file_path(),
        serde_json::to_string_pretty(&state).unwrap_or_default(),
    );
    state
}

#[tauri::command]
fn rebuild_warmup(app: tauri::AppHandle, mode: String) -> WarmupState {
    let _ = fs::remove_file(pipelines_dir().join("pso-warmup.manifest.json"));
    run_warmup(app, mode, true, true, Some(true))
}

#[tauri::command]
fn list_saves() -> Vec<SaveEntry> {
    ensure_portable_dirs();
    let mut entries = Vec::new();
    let root = saves_dir();
    let mut stack = vec![root.clone()];
    while let Some(curr) = stack.pop() {
        if let Ok(rd) = fs::read_dir(&curr) {
            for item in rd.flatten() {
                let p = item.path();
                let fname = item.file_name().to_string_lossy().to_string();
                if p.is_dir() {
                    let lower = fname.to_ascii_lowercase();
                    if lower != "_backups" && !lower.starts_with("saves-backup-") && lower != "temp" {
                        stack.push(p);
                    }
                    continue;
                }
                if let Ok(meta) = item.metadata()
                    && meta.is_file()
                {
                    let rel = p
                        .strip_prefix(&root)
                        .map(|r| r.display().to_string())
                        .unwrap_or(fname);
                    let modified = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| format!("{}s ago", now_epoch().saturating_sub(d.as_secs())))
                        .unwrap_or_else(|| "Unknown".into());
                    entries.push(SaveEntry {
                        name: rel,
                        size_bytes: meta.len(),
                        modified,
                    });
                }
            }
        }
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    entries
}

#[tauri::command]
fn backup_saves() -> Result<String, String> {
    ensure_portable_dirs();
    let src = saves_dir();
    let backup_dir = data_dir().join("save-backups").join(format!("backup-{}", now_epoch()));
    fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;
    let mut count = 0usize;
    if let Ok(rd) = fs::read_dir(&src) {
        for item in rd.flatten() {
            let p = item.path();
            if p.is_file() {
                let dst = backup_dir.join(item.file_name());
                fs::copy(&p, &dst).map_err(|e| e.to_string())?;
                count += 1;
            }
        }
    }
    Ok(format!("Backed up {count} file(s) to {}", backup_dir.display()))
}

#[tauri::command]
fn read_logs() -> String {
    ensure_portable_dirs();
    let mut chunks = Vec::new();
    let search_dirs = [logs_dir(), resolve_base_dir()];
    for dir in search_dirs {
        if let Ok(rd) = fs::read_dir(&dir) {
            for item in rd.flatten() {
                let p = item.path();
                if let Some(ext) = p.extension().and_then(|e| e.to_str())
                    && (ext.eq_ignore_ascii_case("log") || ext.eq_ignore_ascii_case("txt"))
                {
                    if let Ok(text) = fs::read_to_string(&p) {
                        let tail: Vec<&str> = text.lines().rev().take(80).collect();
                        let tail_joined = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
                        chunks.push(format!("=== {} ===\n{}", p.display(), tail_joined));
                    }
                }
            }
        }
    }
    if chunks.is_empty() {
        format!(
            "No log files yet.\nPortable logs directory: {}\nRun a Dry Run or launch DarkVoid to populate engine logs.",
            logs_dir().display()
        )
    } else {
        chunks.join("\n\n")
    }
}

fn resolved_shader_replace_dir() -> PathBuf {
    let target_replace = data_shaders_dir().join("shader-replace");
    if target_replace.is_dir() {
        return target_replace;
    }
    let base_replace = resolve_base_dir().join("shader-replace");
    if base_replace.is_dir() {
        return base_replace;
    }
    target_replace
}

/// Shared cache/path contract used identically by both `Warm-up` (`--prepare`) and `PLAY`.
fn apply_shared_engine_env(cmd: &mut Command) {
    cmd.env("LARP_DATA_DIR", saves_dir())
        .env("LARP_CACHE_DIR", pipelines_dir())
        .env("LARP_SHADER_REPLACE", resolved_shader_replace_dir())
        .env("DARKVOID_SHADER_DIR", data_shaders_dir())
        .env("DARKVOID_ZLIB_CACHE_DIR", zlib_cache_dir());
}

#[tauri::command]
fn launch_game(game_exe: String, console: String, dry_run: bool) -> Result<String, String> {
    ensure_portable_dirs();
    let base = resolve_base_dir();
    let engine = base.join("darkvoid-engine.exe");
    if !engine.is_file() {
        return Err(format!("darkvoid-engine.exe not found at {}", engine.display()));
    }
    let mut cmd = silent_command(&engine);
    cmd.current_dir(&base);
    apply_shared_engine_env(&mut cmd);
    cmd.args([
        "--config",
        &config_file_path().display().to_string(),
        "--console",
        &console,
    ]);
    let manifest = shader_manifest_file();
    if manifest.is_file() {
        cmd.args(["--shader-manifest", &manifest.display().to_string()]);
    }
    let cfg = load_graphics_config();
    if cfg.core.skip_intro {
        cmd.arg("--skip-intro");
        cmd.env("DARKVOID_SKIP_INTRO", "1");
        cmd.env("LARP_SKIP_INTRO", "1");
    }
    // Skip redundant launch-time preparation & blocking banner when Stage 1 + Stage 2 are warm
    let warmup = get_warmup_status();
    if warmup.status == "warmed" {
        cmd.env("DARKVOID_SKIP_PREPARE", "1");
        cmd.env("LARP_SKIP_PREPARE", "1");
        cmd.env("LARP_LAZY_PIPELINES", "1");
        cmd.env("LARP_PRELOAD_NO_DEPTH", "auto");
        cmd.env("LARP_PIPELINE_BANNER", "off");
    }
    if dry_run {
        cmd.arg("--dry-run");
        let out = cmd.output().map_err(|e| e.to_string())?;
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    let game_path = PathBuf::from(&game_exe);
    if !game_path.is_file() {
        return Err(format!("Game executable not found: {}", game_path.display()));
    }
    // Capture runtime stdout/stderr to data\logs\engine.log (rotating previous run)
    let log_dir = logs_dir();
    let _ = fs::create_dir_all(&log_dir);
    let engine_log = log_dir.join("engine.log");
    let prev_log = log_dir.join("engine.previous.log");
    if engine_log.is_file() {
        let _ = fs::rename(&engine_log, &prev_log);
    }
    if let Ok(log_file) = fs::File::create(&engine_log) {
        if let Ok(err_file) = log_file.try_clone() {
            cmd.stdout(std::process::Stdio::from(log_file))
                .stderr(std::process::Stdio::from(err_file));
        }
    }
    cmd.args(["--game-exe", &game_exe]);
    cmd.spawn().map_err(|e| format!("Failed to spawn engine: {e}"))?;
    Ok(if warmup.status == "warmed" {
        format!("Launched DarkVoid ({console}) from warm cache (log: data\\logs\\engine.log)")
    } else {
        format!("Launched DarkVoid ({console}) (log: data\\logs\\engine.log)")
    })
}

#[tauri::command]
fn run_mods_list() -> String {
    let base = resolve_base_dir();
    let cli = base.join("darkvoid-cli.exe");
    let mdir = mods_dir();
    run_capture(&cli, &["mods", "list", "--dir", &mdir.display().to_string()])
}

#[tauri::command]
fn run_nvprofile_status() -> String {
    let nv = resolve_base_dir().join("darkvoid-nvprofile.exe");
    run_capture(&nv, &["status"])
}

#[tauri::command]
fn run_nvprofile_apply() -> String {
    let nv = resolve_base_dir().join("darkvoid-nvprofile.exe");
    run_capture(&nv, &["apply"])
}

#[tauri::command]
fn run_dxcache_status(dry_run: bool) -> String {
    let nv = resolve_base_dir().join("darkvoid-nvprofile.exe");
    if dry_run {
        run_capture(&nv, &["dxcache", "--dry-run"])
    } else {
        run_capture(&nv, &["dxcache"])
    }
}

#[tauri::command]
fn scan_external_saves() -> Vec<saves_import::ExternalSaveCandidate> {
    saves_import::scan_external_saves()
}

#[tauri::command]
fn import_external_save(source_path: String) -> Result<saves_import::ImportSaveResult, String> {
    ensure_portable_dirs();
    saves_import::import_external_save(Path::new(&source_path), &saves_dir())
}

#[tauri::command]
fn get_paths_config() -> LauncherPaths {
    load_paths()
}

#[tauri::command]
fn save_paths_config(paths: LauncherPaths) -> Result<LauncherPaths, String> {
    let file = paths_file_path();
    if file.exists() {
        let bak = PathBuf::from(format!("{}.bak", file.display()));
        let _ = fs::copy(&file, &bak);
    }
    let json = serde_json::to_string_pretty(&paths).map_err(|e| e.to_string())?;
    let tmp = PathBuf::from(format!("{}.tmp", file.display()));
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &file).map_err(|e| e.to_string())?;
    ensure_portable_dirs();
    Ok(load_paths())
}

#[tauri::command]
fn reset_paths_config() -> Result<LauncherPaths, String> {
    let defaults = LauncherPaths::default();
    save_paths_config(defaults)
}

#[tauri::command]
fn check_dependencies() -> deps::DependencyReport {
    let hw = query_gpu_info();
    let p = load_paths();
    let fallbacks: Vec<PathBuf> = p
        .fallback_sdk_dirs
        .iter()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .collect();
    deps::check_dependencies(Path::new(&p.runtime_dir), &hw.driver_version, &fallbacks)
}

#[tauri::command]
fn install_missing_dependencies(
    app: tauri::AppHandle,
    ids: Vec<String>,
) -> Result<deps::DependencyReport, String> {
    let hw = query_gpu_info();
    let p = load_paths();
    let fallbacks: Vec<PathBuf> = p
        .fallback_sdk_dirs
        .iter()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .collect();
    deps::install_missing_dependencies(
        &app,
        Path::new(&p.runtime_dir),
        &hw.driver_version,
        &fallbacks,
        ids,
    )
}

#[tauri::command]
fn run_verify_runtimes() -> String {
    let root = resolve_project_root();
    let script = root.join("scripts").join("get-runtimes.ps1");
    let base = resolve_base_dir();
    match silent_command("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script.display().to_string(),
            "-VerifyOnly",
            "-Destination",
            &base.display().to_string(),
        ])
        .output()
    {
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Err(err) => format!("error running verifier: {err}"),
    }
}

#[tauri::command]
fn run_benchmark(console: String, sweep: Option<String>, mock: bool) -> String {
    let cli = resolve_base_dir().join("darkvoid-cli.exe");
    let mut args = vec!["bench".to_string(), "--console".to_string(), console];
    if let Some(s) = sweep.filter(|v| !v.is_empty()) {
        args.push("--sweep".into());
        args.push(s);
        args.push("--values".into());
        args.push("dlss,fsr,xess".into());
        args.push("--dry-run".into());
    } else if mock {
        args.push("--mock".into());
        args.push("--format".into());
        args.push("json".into());
    } else {
        args.push("--dry-run".into());
        args.push("--format".into());
        args.push("json".into());
    }
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_capture(&cli, &refs)
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: Option<String>,
    pub message: String,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[tauri::command]
fn check_for_updates() -> UpdateInfo {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let script = "$ErrorActionPreference='Stop'; try { $r = Invoke-RestMethod -Uri 'https://api.github.com/repos/sakfi/DarkVoid/releases/latest' -Headers @{ 'User-Agent'='DarkVoid-Launcher' } -TimeoutSec 10; @{ tag=$r.tag_name; url=$r.html_url; name=$r.name } | ConvertTo-Json -Compress } catch { if ($_.Exception.Response.StatusCode.value__ -eq 404) { 'NONE' } else { 'ERR:' + $_.Exception.Message } }";
    let out = silent_command("powershell")
        .args(["-NoProfile", "-Command", script])
        .output();

    let Ok(output) = out else {
        return UpdateInfo {
            current_version: current,
            latest_version: None,
            update_available: false,
            release_url: None,
            message: "Unable to launch update check.".into(),
        };
    };

    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if raw == "NONE" || raw.is_empty() {
        return UpdateInfo {
            current_version: current,
            latest_version: None,
            update_available: false,
            release_url: Some("https://github.com/sakfi/DarkVoid/releases".into()),
            message: "No published GitHub release yet.".into(),
        };
    }
    if let Some(err) = raw.strip_prefix("ERR:") {
        return UpdateInfo {
            current_version: current,
            latest_version: None,
            update_available: false,
            release_url: None,
            message: format!("Update check failed: {err}"),
        };
    }

    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
        let tag = val.get("tag").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let url = val
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("https://github.com/sakfi/DarkVoid/releases")
            .to_string();
        let newer = !tag.is_empty() && parse_semver(&tag) > parse_semver(&current);
        return UpdateInfo {
            current_version: current.clone(),
            latest_version: if tag.is_empty() { None } else { Some(tag.clone()) },
            update_available: newer,
            release_url: Some(url),
            message: if newer {
                format!("Update available: {tag} (current v{current})")
            } else {
                format!("You are up to date (v{current}).")
            },
        };
    }

    UpdateInfo {
        current_version: current,
        latest_version: None,
        update_available: false,
        release_url: None,
        message: "Unexpected response from GitHub API.".into(),
    }
}

#[tauri::command]
fn open_release_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/sakfi/DarkVoid") {
        return Err("Refusing to open non-repository URL.".into());
    }
    silent_command("cmd")
        .args(["/c", "start", "", &url])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn install_update(app: tauri::AppHandle, version: String) -> Result<(), String> {
    ensure_portable_dirs();
    updater::install_update(&app, &version, &logs_dir())
}

#[tauri::command]
fn open_folder(target: String) -> Result<(), String> {
    ensure_portable_dirs();
    let path = match target.as_str() {
        "dist" => resolve_base_dir(),
        "data" => data_dir(),
        "save" => saves_dir(),
        "shaders" => data_shaders_dir(),
        "pipelines" => pipelines_dir(),
        "zlib" => zlib_cache_dir(),
        "artwork" => artwork_dir(),
        "mods" => mods_dir(),
        "logs" => logs_dir(),
        other => PathBuf::from(other),
    };
    let _ = fs::create_dir_all(&path);
    silent_command("explorer")
        .arg(&path)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    // Proxy-DLL hardening: restrict dynamic DLL searches to System32 first.
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
        };
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }

    ensure_portable_dirs();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_workspace_info,
            get_paths_config,
            save_paths_config,
            reset_paths_config,
            detect_hardware,
            load_graphics_config,
            save_graphics_config,
            auto_optimize_config,
            load_library,
            save_library,
            add_game_folder,
            get_artwork_data,
            get_warmup_status,
            run_warmup,
            verify_warmup,
            rebuild_warmup,
            list_saves,
            backup_saves,
            scan_external_saves,
            import_external_save,
            check_dependencies,
            install_missing_dependencies,
            read_logs,
            launch_game,
            run_mods_list,
            run_nvprofile_status,
            run_nvprofile_apply,
            run_dxcache_status,
            run_verify_runtimes,
            run_benchmark,
            check_for_updates,
            install_update,
            open_release_url,
            open_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error running DarkVoid launcher");
}
