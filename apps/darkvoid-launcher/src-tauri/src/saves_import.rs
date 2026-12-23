use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const TITLE_ID: &str = "7952987A";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalSaveCandidate {
    pub source_name: String,
    pub source_path: String,
    pub file_count: usize,
    pub total_size_bytes: u64,
    pub last_modified: String,
    pub last_modified_epoch: u64,
    pub title_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportSaveResult {
    pub backup_path: Option<String>,
    pub copied_files: usize,
    pub total_size_bytes: u64,
    pub destination: String,
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn format_age(epoch: u64) -> String {
    if epoch == 0 {
        return "Unknown".into();
    }
    let diff = now_epoch().saturating_sub(epoch);
    if diff < 60 {
        "Just now".into()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86400 {
        format!("{}h ago", diff / 3600)
    } else {
        format!("{}d ago", diff / 86400)
    }
}

fn should_skip_dir(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "_backups" || lower.starts_with("saves-backup-") || lower == "temp"
}

fn walk_stats(dir: &Path) -> (usize, u64, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut newest = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(curr) = stack.pop() {
        let Ok(rd) = fs::read_dir(&curr) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let p = entry.path();
            if p.is_dir() {
                if !should_skip_dir(&name) {
                    stack.push(p);
                }
            } else if p.is_file() {
                files += 1;
                if let Ok(meta) = entry.metadata() {
                    bytes += meta.len();
                    if let Ok(mod_t) = meta.modified()
                        && let Ok(dur) = mod_t.duration_since(UNIX_EPOCH)
                    {
                        newest = newest.max(dur.as_secs());
                    }
                }
            }
        }
    }
    (files, bytes, newest)
}

fn canonical_key(p: &Path) -> String {
    let raw = fs::canonicalize(p)
        .map(|c| c.display().to_string())
        .unwrap_or_else(|_| p.display().to_string());
    raw.strip_prefix(r"\\?\")
        .unwrap_or(&raw)
        .replace('/', "\\")
        .to_ascii_lowercase()
}

pub fn scan_external_saves() -> Vec<ExternalSaveCandidate> {
    let mut probes: Vec<(&str, PathBuf)> = Vec::new();
    if let Some(roaming) = std::env::var_os("APPDATA") {
        let r = PathBuf::from(roaming);
        // VODKA's real data directory from launcher-config.json (matches <data_dir>\7952987A\)
        let vodka_cfg = r.join("app.skuza.vodka").join("launcher-config.json");
        if let Ok(raw) = fs::read_to_string(&vodka_cfg)
            && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
            && let Some(data_dir) = val
                .get("paths")
                .and_then(|p| p.get("dataDir"))
                .and_then(|v| v.as_str())
        {
            probes.push(("VODKA", PathBuf::from(data_dir).join(TITLE_ID)));
        }
        probes.push(("VODKA", r.join("app.skuza.vodka").join("data").join(TITLE_ID)));
        probes.push(("VODKA", r.join("vodka").join("data").join(TITLE_ID)));
        probes.push(("Kelvaroq", r.join("Kelvaroq").join("data").join(TITLE_ID)));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let l = PathBuf::from(local);
        probes.push(("Kelvaroq", l.join("Kelvaroq").join("data").join(TITLE_ID)));
        probes.push(("VODKA", l.join("app.skuza.vodka").join("data").join(TITLE_ID)));
        probes.push(("LARP", l.join("larp").join("data").join(TITLE_ID)));
    }
    probes.push(("VODKA", PathBuf::from(r"D:\Grand Theft Auto VI\vodka\data").join(TITLE_ID)));
    probes.push(("Kelvaroq", PathBuf::from(r"D:\Grand Theft Auto VI\Kelvaroq\data").join(TITLE_ID)));

    let mut seen = HashSet::new();
    let mut results = Vec::new();
    for (source_name, path) in probes {
        if !path.is_dir() {
            continue;
        }
        let key = canonical_key(&path);
        if !seen.insert(key) {
            continue;
        }
        let saves_sub = path.join("saves");
        let stats_target = if saves_sub.is_dir() {
            saves_sub.as_path()
        } else {
            path.as_path()
        };
        let (file_count, total_size_bytes, newest) = walk_stats(stats_target);
        if file_count == 0 {
            continue;
        }
        let clean_path = fs::canonicalize(&path)
            .map(|c| {
                let s = c.display().to_string();
                s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
            })
            .unwrap_or_else(|_| path.display().to_string());
        results.push(ExternalSaveCandidate {
            source_name: source_name.to_string(),
            source_path: clean_path,
            file_count,
            total_size_bytes,
            last_modified: format_age(newest),
            last_modified_epoch: newest,
            title_id: TITLE_ID.into(),
        });
    }
    results.sort_by(|a, b| b.last_modified_epoch.cmp(&a.last_modified_epoch));
    results
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(usize, u64), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create dir {}: {e}", dst.display()))?;
    let mut copied = 0usize;
    let mut bytes = 0u64;
    let rd = fs::read_dir(src).map_err(|e| format!("read dir {}: {e}", src.display()))?;
    for entry in rd.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let from = entry.path();
        let to = dst.join(&name);
        if from.is_dir() {
            if should_skip_dir(&name_str) {
                continue;
            }
            let (c, b) = copy_dir_recursive(&from, &to)?;
            copied += c;
            bytes += b;
        } else if from.is_file() {
            let len = fs::copy(&from, &to)
                .map_err(|e| format!("copy {} -> {}: {e}", from.display(), to.display()))?;
            copied += 1;
            bytes += len;
        }
    }
    Ok((copied, bytes))
}

/// Preserves the exact `<data_dir>\7952987A\{saves,storage}` layout expected by both
/// VODKA (`larp-hle::modules::xgamesave`), Kelvaroq, and `darkvoid-engine.exe`.
fn resolve_import_pair(source_path: &Path, dest_data_dir: &Path) -> (PathBuf, PathBuf) {
    let base_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_uppercase();

    if base_name == TITLE_ID {
        return (source_path.to_path_buf(), dest_data_dir.join(TITLE_ID));
    }
    if base_name == "SAVES" {
        return (
            source_path.to_path_buf(),
            dest_data_dir.join(TITLE_ID).join("saves"),
        );
    }
    if base_name == "STORAGE" {
        return (
            source_path.to_path_buf(),
            dest_data_dir.join(TITLE_ID).join("storage"),
        );
    }
    let nested_title = source_path.join(TITLE_ID);
    if nested_title.is_dir() {
        return (nested_title, dest_data_dir.join(TITLE_ID));
    }
    (source_path.to_path_buf(), dest_data_dir.join(TITLE_ID).join("saves"))
}

pub fn import_external_save(source_path: &Path, dest_data_dir: &Path) -> Result<ImportSaveResult, String> {
    if !source_path.is_dir() {
        return Err(format!("Source save folder does not exist: {}", source_path.display()));
    }
    let (src_root, dst_root) = resolve_import_pair(source_path, dest_data_dir);
    if canonical_key(&src_root) == canonical_key(&dst_root) {
        return Err("Source and destination save folders are identical.".into());
    }

    fs::create_dir_all(&dst_root)
        .map_err(|e| format!("create save dir {}: {e}", dst_root.display()))?;

    let (existing_files, _, _) = walk_stats(&dst_root);
    let backup_path = if existing_files > 0 {
        let backup_dir = dest_data_dir
            .join("_backups")
            .join(format!("backup-{}", now_epoch()));
        copy_dir_recursive(&dst_root, &backup_dir)?;
        Some(backup_dir.display().to_string())
    } else {
        None
    };

    let (copied_files, total_size_bytes) = copy_dir_recursive(&src_root, &dst_root)?;

    Ok(ImportSaveResult {
        backup_path,
        copied_files,
        total_size_bytes,
        destination: dst_root.display().to_string(),
    })
}
