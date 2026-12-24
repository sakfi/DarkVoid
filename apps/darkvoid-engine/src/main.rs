// DarkVoid Engine — Full Live VODKA 0.9.0 Execution Path + Kelvaroq Helpers + Modloader + Autoscaler

#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod batch_contexts;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod copyback;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod evidence;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod first_person_fov;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod heap_events;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod hooks;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod mips;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod mods;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod pieces;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod rain;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod record_room;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod run;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod shader;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod shader_manifest;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod subrender;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod translate;
mod world_prep;
#[allow(dead_code, unused_imports, unused_variables, clippy::all)]
mod weather;

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use clap::Parser;
use darkvoid_autoscaler::{AutoScaler, FrameSample, ScaleAction};
use darkvoid_bench::HitchPhases;
use darkvoid_config::{EngineExitCode, GraphicsConfig, ShaderManifest, load_or_default};
use darkvoid_modloader::{
    ALIAS_HOOK_EXPORT, DarkVoidTitleInfo, ModConfig, ModKind, PRIMARY_HOOK_EXPORT, TitleMappedFn,
    check_conflicts,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

// Types expected by VODKA's `run.rs` and `translate.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Console {
    SeriesX,
    SeriesS,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unimplemented {
    Trap,
    Zero,
}

#[used]
pub(crate) static BUILD_ID: &str = concat!("DARKVOID-BUILD-ID:", env!("CARGO_PKG_VERSION"), ";");

pub(crate) fn default_paths(paths: Vec<PathBuf>) -> anyhow::Result<Vec<PathBuf>> {
    if !paths.is_empty() {
        return Ok(paths);
    }
    let dir = std::env::var_os("LARP_GAME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| anyhow::anyhow!("no paths given and LARP_GAME_DIR is not set"))?;
    Ok(vec![dir])
}

// =========================================================================
// D3D12 Agility SDK 1.620.2 exports
// =========================================================================
#[unsafe(no_mangle)]
#[used]
pub static D3D12SDKVersion: u32 = 620;

#[repr(transparent)]
pub struct SdkPath(*const u8);
unsafe impl Sync for SdkPath {}

#[unsafe(no_mangle)]
#[used]
pub static D3D12SDKPath: SdkPath = SdkPath(c".\\D3D12\\".as_ptr().cast());

// =========================================================================
// Standardized VODKA 0.9.0 mimalloc global allocator + v3 commit tuning
// =========================================================================
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(windows)]
unsafe extern "C" {
    fn mi_option_set_default(option: i32, value: std::ffi::c_long);
}

#[cfg(windows)]
fn tune_allocator() {
    const MI_OPTION_PURGE_DELAY: i32 = 15;
    const MI_OPTION_PAGE_COMMIT_ON_DEMAND: i32 = 40;
    unsafe {
        mi_option_set_default(MI_OPTION_PURGE_DELAY, 200);
        mi_option_set_default(MI_OPTION_PAGE_COMMIT_ON_DEMAND, 1);
    }
}

// =========================================================================
// Out-of-process watchdog lifecycle (`darkvoid-watch.exe` / `KVLS` contract)
// =========================================================================
static STOP_WORD: AtomicU64 = AtomicU64::new(0);

struct WatchdogGuard(Option<Child>);

impl WatchdogGuard {
    fn spawn_if_present() -> Self {
        let exe = std::env::current_exe().ok();
        let watcher = exe
            .as_deref()
            .and_then(|p| p.parent())
            .map(|dir| dir.join("darkvoid-watch.exe"));
        let Some(watcher_path) = watcher.filter(|p| p.is_file()) else {
            return Self(None);
        };
        let pid = std::process::id().to_string();
        let stop_addr = format!("0x{:x}", (&raw const STOP_WORD) as usize);
        let child = Command::new(watcher_path)
            .arg(pid)
            .arg(stop_addr)
            .spawn()
            .ok();
        Self(child)
    }
}

impl Drop for WatchdogGuard {
    fn drop(&mut self) {
        STOP_WORD.store(0, Ordering::Release);
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

// =========================================================================
// Global Autoscaler Telemetry Bridge (per-frame present hook target)
// =========================================================================
static AUTOSCALER_BRIDGE: OnceLock<Mutex<AutoscalerBridge>> = OnceLock::new();

pub(crate) struct AutoscalerBridge {
    scaler: AutoScaler,
    enabled: bool,
}

impl AutoscalerBridge {
    fn new(cfg: &GraphicsConfig) -> Self {
        Self {
            scaler: AutoScaler::from_config(&cfg.autoscaler),
            enabled: cfg.autoscaler.enabled,
        }
    }

    pub(crate) fn on_frame(&mut self, frame_ms: f64, p99_ms: f64, phases: &HitchPhases) -> f32 {
        if !self.enabled {
            return self.scaler.current_scale();
        }
        match self.scaler.update(FrameSample::from_phases(frame_ms, p99_ms, phases)) {
            ScaleAction::Adjust { from, to, reason } => {
                tracing::info!(from, to, ?reason, "autoscaler: adjusted internal render scale");
                to
            }
            ScaleAction::Hold { scale } => scale,
        }
    }
}

/// Entry point for the present/frame-pacing telemetry hook to feed per-frame metrics.
#[allow(dead_code)]
pub(crate) fn report_frame_telemetry(frame_ms: f64, p99_ms: f64, phases: &HitchPhases) -> f32 {
    if let Some(mutex) = AUTOSCALER_BRIDGE.get()
        && let Ok(mut bridge) = mutex.lock()
    {
        return bridge.on_frame(frame_ms, p99_ms, phases);
    }
    1.0
}

// =========================================================================
// Post-Map C ABI Script Hook Invocation (called from `run::run`)
// =========================================================================
pub(crate) fn invoke_post_map_hooks_for_runtime(
    image_base: *mut c_void,
    image_size: u64,
    exe_path: &Path,
    title_id: Option<u32>,
) {
    let mod_cfg = ModConfig::default();
    let game_key = title_id.map(|id| format!("{id:08X}"));
    let hooks_fired = invoke_post_map_hooks(
        &mod_cfg,
        game_key.as_deref(),
        image_base,
        image_size,
        exe_path,
    );
    tracing::info!(hooks_fired, "darkvoid-modloader: post-map stage complete");
}

fn invoke_post_map_hooks(
    mod_cfg: &ModConfig,
    game_key: Option<&str>,
    image_base: *mut c_void,
    image_size: u64,
    exe_path: &Path,
) -> usize {
    let exe_wide: Vec<u16> = exe_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let info = DarkVoidTitleInfo {
        struct_size: size_of::<DarkVoidTitleInfo>() as u32,
        version: 1,
        image_base,
        image_size,
        exe_path: exe_wide.as_ptr(),
    };
    let mut loaded_count = 0usize;
    for entry in mod_cfg.effective_list(game_key) {
        if let Err(reason) = check_conflicts(&entry.path) {
            tracing::warn!(mod_name = %entry.name, %reason, "modloader: refused conflicting entry");
            continue;
        }
        let wide: Vec<u16> = entry
            .path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let handle = unsafe { LoadLibraryW(wide.as_ptr()) };
        if handle.is_null() {
            tracing::warn!(path = %entry.path.display(), "modloader: LoadLibraryW failed");
            continue;
        }
        if entry.kind == ModKind::ScriptHook {
            let primary = format!("{PRIMARY_HOOK_EXPORT}\0");
            let alias = format!("{ALIAS_HOOK_EXPORT}\0");
            let proc_ptr = unsafe {
                GetProcAddress(handle, primary.as_ptr())
                    .or_else(|| GetProcAddress(handle, alias.as_ptr()))
            };
            if let Some(sym) = proc_ptr {
                let callback: TitleMappedFn = unsafe { std::mem::transmute(sym) };
                let rc = unsafe { callback(&info) };
                if rc != 0 {
                    tracing::warn!(mod_name = %entry.name, rc, "modloader: hook callback returned non-zero");
                    continue;
                }
                loaded_count += 1;
            } else {
                tracing::warn!(mod_name = %entry.name, "modloader: missing mapped-title callback export");
            }
        } else {
            loaded_count += 1;
        }
    }
    loaded_count
}

// =========================================================================
// CLI
// =========================================================================
#[derive(Debug, Parser)]
#[command(
    name = "darkvoid-engine",
    about = "DarkVoid runtime engine (VODKA 0.9.0 full live runtime + Kelvaroq helpers)"
)]
struct Args {
    /// Path to `graphics.json` configuration file.
    #[arg(long, default_value = "graphics.json")]
    config: PathBuf,

    /// Path to `shader-manifest.json`.
    #[arg(long, default_value = "shaders/shader-manifest.json")]
    shader_manifest: PathBuf,

    /// Console profile to target (series-x or series-s).
    #[arg(long, default_value = "series-s")]
    console: String,

    /// Path to the user-supplied Xbox Series title executable (falls back to `DARKVOID_BENCH_GAME`).
    #[arg(long)]
    game_exe: Option<PathBuf>,

    /// Map title image and bind imports without jumping into guest code.
    #[arg(long)]
    no_execute: bool,

    /// Print resolved config, linked runtime status, shader manifest, and exit.
    #[arg(long)]
    dry_run: bool,

    /// Run offline two-stage shader translation & D3D12 PSO pipeline preparation.
    #[arg(long)]
    prepare: bool,

    /// Preparation mode (fast, balanced, or full).
    #[arg(long, default_value = "balanced")]
    prepare_mode: String,

    /// Worker thread count for --prepare.
    #[arg(long)]
    prepare_jobs: Option<usize>,

    /// Run Stage 2 Kelvaroq-style pipeline cache & world-preparation pass.
    #[arg(long)]
    world_prep: bool,

    /// Stage 2 stop target (menu or world).
    #[arg(long, default_value = "world")]
    world_prep_stop: String,

    /// Pass intro-skip arguments to the title (also honored via DARKVOID_SKIP_INTRO=1).
    #[arg(long)]
    skip_intro: bool,
}

fn apply_runtime_options(cfg: &GraphicsConfig) {
    unsafe {
        std::env::set_var(
            "KELVAROQ_INDIRECT_GUARD",
            if cfg.gpu.indirect_guard { "1" } else { "0" },
        );
        std::env::set_var(
            "KELVAROQ_VRAM_SPILL",
            if cfg.gpu.vram_spill_allowed { "1" } else { "0" },
        );
        std::env::set_var(
            "LARP_FRAME_PACING",
            if cfg.frame_pacing.smooth_enabled { "1" } else { "0" },
        );
        std::env::set_var(
            "LARP_FRAME_WAITABLE_TIMER",
            if cfg.frame_pacing.waitable_timer { "1" } else { "0" },
        );
        std::env::set_var(
            "LARP_DSTORAGE_STORE_ZLIB",
            if cfg.gpu.dstorage_store_zlib { "1" } else { "0" },
        );
        std::env::set_var(
            "LARP_QUEUE_COALESCE",
            if cfg.gpu.queue_coalesce { "1" } else { "0" },
        );
        if !cfg.shaders.cut_toggles.is_empty() {
            std::env::set_var("DARKVOID_SHADER_CUTS", cfg.shaders.cut_toggles.join(","));
        }
    }
}

fn main() -> ExitCode {
    tune_allocator();
    let args = Args::parse();

    let (cfg, backup) = match load_or_default(&args.config) {
        Ok(res) => res,
        Err(err) => {
            eprintln!("darkvoid-engine: config error: {err}");
            return ExitCode::from(EngineExitCode::StartupError.as_u8());
        }
    };
    if let Some(bak) = backup {
        eprintln!(
            "darkvoid-engine: corrupt config backed up to {}",
            bak.display()
        );
    }

    apply_runtime_options(&cfg);
    let _ = AUTOSCALER_BRIDGE.set(Mutex::new(AutoscalerBridge::new(&cfg)));
    let indirect_guard = larp_gpu::indirect::indirect_guard_enabled(cfg.gpu.indirect_guard);

    let manifest_summary = match ShaderManifest::load(&args.shader_manifest) {
        Ok(manifest) => {
            let stale = manifest.detect_stale_retired();
            if !stale.is_empty() && cfg.shaders.reject_stale_pack {
                eprintln!(
                    "darkvoid-engine: WARNING — {} retired shader(s) present in manifest: {}",
                    stale.len(),
                    stale.join(", ")
                );
            }
            format!(
                "loaded (dxil={}, cuts={}, retired_flagged={}, failed={})",
                manifest.dxil.len(),
                manifest.cut_toggles.len(),
                stale.len(),
                manifest.failed_count
            )
        }
        Err(err) => {
            if args.dry_run {
                format!("unavailable ({err})")
            } else {
                eprintln!("darkvoid-engine: failed to load shader manifest: {err}");
                return ExitCode::from(EngineExitCode::StartupError.as_u8());
            }
        }
    };

    if args.dry_run {
        let scale = report_frame_telemetry(16.67, 17.5, &HitchPhases::default());
        println!(
            "darkvoid-engine [dry-run]: console={}, indirect_guard={}, vram_spill={}, smooth_pacing={}, waitable_timer={}, autoscaler={} (target={}fps, scale={:.2}), cut_toggles={:?}, runtime=larp-full-handoff-wired, shaders={}",
            args.console,
            indirect_guard,
            cfg.gpu.vram_spill_allowed,
            cfg.frame_pacing.smooth_enabled,
            cfg.frame_pacing.waitable_timer,
            cfg.autoscaler.enabled,
            cfg.autoscaler.target_fps,
            scale,
            cfg.shaders.cut_toggles,
            manifest_summary,
        );
        return ExitCode::from(EngineExitCode::Normal.as_u8());
    }

    if args.world_prep {
        let stop_mode = world_prep::WorldPrepStop::from_arg(&args.world_prep_stop);
        world_prep::set_record_only(stop_mode == world_prep::WorldPrepStop::Menu);
        let cache_dir = std::env::var_os("LARP_CACHE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("data/cache/pipelines"));
        println!(
            "darkvoid-engine [world-prep]: stop={:?}, cache_dir={}",
            stop_mode,
            cache_dir.display()
        );
        match world_prep::run_world_prep(&cache_dir, stop_mode) {
            Ok(p) => {
                world_prep::note_pipeline_created();
                println!(
                    "darkvoid-engine [world-prep]: done (blobs={}, status={})",
                    p.blobs_cached, p.world_prep_status
                );
                return ExitCode::from(EngineExitCode::Normal.as_u8());
            }
            Err(err) => {
                eprintln!("darkvoid-engine: world-prep error: {err:#}");
                return ExitCode::from(EngineExitCode::StartupError.as_u8());
            }
        }
    }

    if args.prepare {
        let mode = match args.prepare_mode.to_ascii_lowercase().as_str() {
            "fast" => translate::PrepareMode::Fast,
            "full" | "complete" => translate::PrepareMode::Full,
            _ => translate::PrepareMode::Balanced,
        };
        let mut paths = Vec::new();
        if let Some(ref exe) = args.game_exe {
            if let Some(dir) = exe.parent() {
                paths.push(dir.to_path_buf());
                unsafe {
                    std::env::set_var("LARP_GAME_DIR", dir);
                }
            }
        }
        let jobs = args.prepare_jobs.or_else(|| {
            std::thread::available_parallelism()
                .ok()
                .map(|n| n.get().saturating_sub(2).max(1))
        });
        println!(
            "darkvoid-engine [prepare]: mode={:?}, jobs={:?}, indirect_guard={}, samplers=27-primed, pso_split=depth-sync/color-async",
            mode, jobs, indirect_guard
        );
        if let Err(err) = translate::prepare_shaders(paths, mode, jobs) {
            eprintln!("darkvoid-engine: prepare error: {err:#}");
            return ExitCode::from(EngineExitCode::StartupError.as_u8());
        }
        println!("darkvoid-engine [prepare]: done");
        return ExitCode::from(EngineExitCode::Normal.as_u8());
    }

    let game_exe = args
        .game_exe
        .clone()
        .or_else(|| std::env::var_os("DARKVOID_BENCH_GAME").map(PathBuf::from));
    let Some(exe) = game_exe else {
        eprintln!("darkvoid-engine: missing --game-exe <PATH> (or set DARKVOID_BENCH_GAME).");
        return ExitCode::from(EngineExitCode::StartupError.as_u8());
    };
    if !exe.is_file() {
        eprintln!("darkvoid-engine: title executable not found: {}", exe.display());
        return ExitCode::from(EngineExitCode::StartupError.as_u8());
    }

    let console = if args.console.eq_ignore_ascii_case("series-x") {
        Console::SeriesX
    } else {
        Console::SeriesS
    };

    let skip_intro = args.skip_intro
        || std::env::var_os("DARKVOID_SKIP_INTRO").is_some_and(|v| v == "1")
        || std::env::var_os("LARP_SKIP_INTRO").is_some_and(|v| v == "1");
    let mut title_args: Vec<String> = Vec::new();
    if skip_intro {
        title_args.push("-skipIntro".to_string());
        println!("darkvoid-engine: skip_intro enabled (forwarding -skipIntro to title)");
    }

    let _watchdog = WatchdogGuard::spawn_if_present();
    if let Err(err) = run::run(
        &exe,
        Unimplemented::Trap,
        false,
        !args.no_execute,
        console,
        None,
        None,
        &title_args,
    ) {
        let msg = format!("{err:#}");
        eprintln!("darkvoid-engine: runtime error: {msg}");
        let code = if msg.to_ascii_lowercase().contains("device") && msg.to_ascii_lowercase().contains("removed") {
            EngineExitCode::DeviceRemoved
        } else if msg.to_ascii_lowercase().contains("out of memory") {
            EngineExitCode::OutOfMemory
        } else {
            EngineExitCode::Crash
        };
        return ExitCode::from(code.as_u8());
    }
    ExitCode::from(EngineExitCode::Normal.as_u8())
}
