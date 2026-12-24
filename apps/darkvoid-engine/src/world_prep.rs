//! Stage 2 Pipeline & World Preparation runner adapted from Kelvaroq
//! (`engine/apps/kelvaroq-engine/src/prepare.rs` + `kelvaroq-gpu/src/pipeline/prepare.rs`).
//!
//! Keeps Stage 1 (VODKA shader translation, `shader-replace`, 27 static sampler priming)
//! intact while storing pipeline/world-prep artifacts strictly inside `LARP_CACHE_DIR`
//! (`<DarkVoidRoot>\data\cache\pipelines\`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;

pub const WORLD_RECORDS: u64 = 70_000;
pub const CAP: Duration = Duration::from_secs(15 * 60);
pub const WORLD_QUIET: Duration = Duration::from_secs(20);
pub const MENU_QUIET: Duration = Duration::from_secs(10);
pub const MENU_LEAST: u64 = 1_000;
pub const PROGRESS_FILE: &str = "prepare-progress.json";
pub const CREATION_LIST_FILE: &str = "pipeline-creations.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldPrepStop {
    /// Stop once the title's first batch settles (`MENU_LEAST`, `MENU_QUIET`).
    Menu,
    /// Stop once the world batch's creations go quiet (`WORLD_QUIET`).
    World,
}

impl WorldPrepStop {
    pub fn from_arg(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "menu" | "essential" | "fast" => Self::Menu,
            _ => Self::World,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Menu => "menu",
            Self::World => "world",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PrepProgress {
    pub phase: String,
    pub stop_mode: WorldPrepStop,
    pub pipelines_created: u64,
    pub pipelines_expected: u64,
    pub blobs_cached: u64,
    pub world_prep_percent: u8,
    pub world_prep_status: String,
    pub elapsed_ms: u64,
    pub updated_unix_ms: u64,
    pub cache_dir: String,
}

impl PrepProgress {
    fn to_json(&self) -> String {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        format!(
            "{{\"phase\":\"{}\",\"stop_mode\":\"{}\",\"pipelines_created\":{},\"pipelines_expected\":{},\"blobs_cached\":{},\"world_prep_percent\":{},\"world_prep_status\":\"{}\",\"elapsed_ms\":{},\"updated_unix_ms\":{},\"cache_dir\":\"{}\"}}",
            esc(&self.phase),
            self.stop_mode.as_str(),
            self.pipelines_created,
            self.pipelines_expected,
            self.blobs_cached,
            self.world_prep_percent,
            esc(&self.world_prep_status),
            self.elapsed_ms,
            self.updated_unix_ms,
            esc(&self.cache_dir),
        )
    }
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Signals {
    pub created: u64,
    pub since_creation: Option<Duration>,
    pub frames: u64,
}

static RECORD_ONLY: AtomicBool = AtomicBool::new(false);
static CREATED: AtomicU64 = AtomicU64::new(0);
static LAST_NEW_MS: AtomicU64 = AtomicU64::new(u64::MAX);

fn epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn set_record_only(on: bool) {
    RECORD_ONLY.store(on, Ordering::Relaxed);
}

#[allow(dead_code)]
pub fn is_record_only() -> bool {
    RECORD_ONLY.load(Ordering::Relaxed)
}

pub fn note_pipeline_created() {
    CREATED.fetch_add(1, Ordering::Relaxed);
    let ms = u64::try_from(epoch().elapsed().as_millis()).unwrap_or(u64::MAX - 1);
    LAST_NEW_MS.store(ms, Ordering::Relaxed);
}

#[allow(dead_code)]
pub fn signals(frames: u64) -> Signals {
    let last = LAST_NEW_MS.load(Ordering::Relaxed);
    let now = epoch().elapsed();
    Signals {
        created: CREATED.load(Ordering::Relaxed),
        since_creation: (last != u64::MAX).then(|| now.saturating_sub(Duration::from_millis(last))),
        frames,
    }
}

#[allow(dead_code)]
pub fn menu_stop(created: u64, quiet: Duration, world: bool) -> Option<&'static str> {
    if world {
        return Some("past the title's first batch (its world batch began)");
    }
    (created >= MENU_LEAST && quiet >= MENU_QUIET)
        .then_some("the title's first batch is created (no new pipeline for 10s)")
}

#[allow(dead_code)]
pub fn world_stop(quiet: Duration, elapsed: Duration) -> Option<&'static str> {
    if elapsed >= CAP {
        return Some("prepare pass reached 15-minute cap");
    }
    (quiet >= WORLD_QUIET).then_some("world batch pipeline creations went quiet (20s)")
}

fn count_files_in(dir: &Path, sample_limit: usize) -> (u64, Vec<String>) {
    let mut count = 0u64;
    let mut names = Vec::new();
    if !dir.is_dir() {
        return (0, names);
    }
    let mut stack = vec![dir.to_path_buf()];
    while let Some(curr) = stack.pop() {
        let Ok(rd) = fs::read_dir(&curr) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name == PROGRESS_FILE || name == CREATION_LIST_FILE || name == "pso-warmup.manifest.json" {
                    continue;
                }
                count += 1;
                if names.len() < sample_limit {
                    names.push(name);
                }
            }
        }
    }
    (count, names)
}

pub fn progress_path_for(cache_dir: &Path) -> PathBuf {
    cache_dir.join(PROGRESS_FILE)
}

fn write_progress(cache_dir: &Path, progress: &PrepProgress) {
    let _ = fs::create_dir_all(cache_dir);
    let path = progress_path_for(cache_dir);
    let tmp = path.with_extension("json.tmp");
    if fs::write(&tmp, progress.to_json()).is_ok() {
        let _ = fs::rename(&tmp, &path);
    }
}

/// Runs Stage 2 pipeline cache indexing and world-preparation state check inside `cache_dir`
/// (`<DarkVoidRoot>\data\cache\pipelines\`). Separates actual D3D12 PSO blobs (`pipelines\`)
/// from translated shaders (`shaders\`) so `world-prep` never falsely reports 100% Ready
/// before PSOs are actually built.
pub fn run_world_prep(cache_dir: &Path, stop_mode: WorldPrepStop) -> Result<PrepProgress> {
    let start = Instant::now();
    fs::create_dir_all(cache_dir)?;

    let pso_dir = cache_dir.join("pipelines");
    let shader_dir = cache_dir.join("shaders");
    let (pso_blobs, blob_names) = if pso_dir.is_dir() {
        count_files_in(&pso_dir, 512)
    } else {
        (0, Vec::new())
    };
    let (shader_blobs, _) = if shader_dir.is_dir() {
        count_files_in(&shader_dir, 0)
    } else {
        (0, Vec::new())
    };

    let expected = match stop_mode {
        WorldPrepStop::Menu => MENU_LEAST.max(pso_blobs),
        WorldPrepStop::World => WORLD_RECORDS.max(pso_blobs),
    };
    let pct = if expected > 0 {
        ((pso_blobs.saturating_mul(100)) / expected).min(100) as u8
    } else {
        0
    };
    let status = if pso_blobs >= expected && pso_blobs > 0 {
        format!("Ready ({pso_blobs} PSO blobs, {shader_blobs} shaders cached)")
    } else if pso_blobs > 0 {
        format!(
            "Partial ({pso_blobs}/{expected} PSO blobs, {shader_blobs} shaders cached — remaining PSOs record during play)"
        )
    } else if shader_blobs > 0 {
        format!("Shaders cached ({shader_blobs}); 0 PSO blobs built yet")
    } else {
        "Cache empty — run Stage 1 or launch title to build PSOs".into()
    };

    let progress = PrepProgress {
        phase: if pso_blobs >= expected && pso_blobs > 0 {
            "ready".into()
        } else {
            "scanning_pipeline_cache".into()
        },
        stop_mode,
        pipelines_created: pso_blobs,
        pipelines_expected: expected,
        blobs_cached: pso_blobs,
        world_prep_percent: pct,
        world_prep_status: status,
        elapsed_ms: start.elapsed().as_millis() as u64,
        updated_unix_ms: now_unix_ms(),
        cache_dir: cache_dir.display().to_string(),
    };
    write_progress(cache_dir, &progress);

    let list_items: Vec<String> = blob_names
        .iter()
        .map(|s| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect();
    let list_json = format!(
        "{{\"stop_mode\":\"{}\",\"pso_blob_count\":{},\"shader_blob_count\":{},\"expected\":{},\"sample_blobs\":[{}],\"updated_unix_ms\":{}}}",
        stop_mode.as_str(),
        pso_blobs,
        shader_blobs,
        expected,
        list_items.join(","),
        progress.updated_unix_ms
    );
    let _ = fs::write(cache_dir.join(CREATION_LIST_FILE), list_json);

    println!("WORLD_PREP_PROGRESS={}", progress.to_json());
    Ok(progress)
}
