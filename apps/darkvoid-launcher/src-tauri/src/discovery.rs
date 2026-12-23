use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const COMPANION_DLLS: &[&str] = &[
    "xboxbvhbuilder.dll",
    "amd_fidelityfx_loader_xbox.dll",
    "libhttpclient.gdk.dll",
    "bink2scarlett.dll",
];

const ART_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp"];
const MAX_SCAN_DEPTH: usize = 3;
const MAX_SCAN_DIRS: usize = 400;
const MAX_ART_BYTES: u64 = 24 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DiscoveredGame {
    pub root_dir: String,
    pub exe_path: String,
    pub title: String,
    pub publisher: String,
    pub title_id: String,
    pub version: String,
    pub missing_dlls: Vec<String>,
    pub found_dlls: Vec<String>,
    pub hero_cached_path: String,
    pub poster_cached_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ArtworkPayload {
    pub title_id: String,
    pub hero_data_url: Option<String>,
    pub poster_data_url: Option<String>,
}

fn strip_verbatim(path: &str) -> String {
    path.strip_prefix(r"\\?\").unwrap_or(path).to_string()
}

pub fn canonical_exe_key(exe_path: &str) -> String {
    let p = Path::new(exe_path);
    let resolved = if p.exists() {
        fs::canonicalize(p)
            .map(|c| strip_verbatim(&c.display().to_string()))
            .unwrap_or_else(|_| exe_path.to_string())
    } else {
        exe_path.to_string()
    };
    resolved.replace('/', "\\").trim().to_lowercase()
}

fn find_file_case_insensitive(dir: &Path, target_name: &str) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case(target_name) {
            let p = entry.path();
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn find_manifest_root(start: &Path) -> Option<PathBuf> {
    let root = if start.is_file() {
        start.parent()?.to_path_buf()
    } else {
        start.to_path_buf()
    };

    let has_game_marker = |dir: &Path| -> bool {
        find_file_case_insensitive(dir, "MicrosoftGame.Config").is_some()
            || find_file_case_insensitive(dir, "appxmanifest.xml").is_some()
            || find_file_case_insensitive(dir, "game_scarlett_master.exe").is_some()
    };

    if has_game_marker(&root) {
        return Some(root);
    }

    let mut level = vec![root];
    let mut opened = 0usize;
    for _depth in 1..=MAX_SCAN_DEPTH {
        let mut next = Vec::new();
        for parent in level {
            let Ok(rd) = fs::read_dir(&parent) else {
                continue;
            };
            let mut dirs: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            for child in dirs {
                opened += 1;
                if opened > MAX_SCAN_DIRS {
                    return None;
                }
                if has_game_marker(&child) {
                    return Some(child);
                }
                next.push(child);
            }
        }
        if next.is_empty() {
            break;
        }
        level = next;
    }
    None
}

fn strip_xml_comments(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 4..].find("-->") {
            rest = &rest[start + 4 + end + 3..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn xml_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .trim()
        .to_string()
}

fn extract_tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let lower = xml.to_ascii_lowercase();
    let start = lower.find(&open.to_ascii_lowercase())?;
    let after = start + open.len();
    let end = lower[after..].find(&close.to_ascii_lowercase())?;
    let value = xml_unescape(&xml[after..after + end]);
    if value.is_empty() || value.to_ascii_lowercase().starts_with("ms-resource:") {
        None
    } else {
        Some(value)
    }
}

fn extract_attr(xml: &str, elem_hint: Option<&str>, attr: &str) -> Option<String> {
    let slice = if let Some(hint) = elem_hint {
        let lower = xml.to_ascii_lowercase();
        let needle = format!("<{}", hint.to_ascii_lowercase());
        let start = lower.find(&needle)?;
        let end = lower[start..].find('>')? + start + 1;
        &xml[start..end]
    } else {
        xml
    };

    let lower = slice.to_ascii_lowercase();
    let needle = format!("{}=", attr.to_ascii_lowercase());
    let mut search_from = 0usize;
    while let Some(pos) = lower[search_from..].find(&needle) {
        let abs = search_from + pos;
        let prev_ok = abs == 0
            || slice
                .as_bytes()
                .get(abs - 1)
                .map(|b| b.is_ascii_whitespace() || *b == b'<')
                .unwrap_or(true);
        if prev_ok {
            let val_start = abs + needle.len();
            let quote = *slice.as_bytes().get(val_start)?;
            if quote == b'"' || quote == b'\'' {
                let inner = &slice[val_start + 1..];
                let end = inner.find(quote as char)?;
                let value = xml_unescape(&inner[..end]);
                if !value.is_empty() && !value.to_ascii_lowercase().starts_with("ms-resource:") {
                    return Some(value);
                }
            }
        }
        search_from = abs + needle.len();
    }
    None
}

fn clean_display_name(raw: Option<String>, exe_name: &str) -> Option<String> {
    let s = raw?;
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stem = Path::new(exe_name)
        .file_stem()
        .and_then(|v| v.to_str())
        .unwrap_or("");
    if !stem.is_empty() && trimmed.eq_ignore_ascii_case(stem) {
        return None;
    }
    Some(trimmed.to_string())
}

fn resolve_art_asset(root: &Path, relative: &str) -> Option<PathBuf> {
    let rel = relative.trim();
    if rel.is_empty() || rel.contains(':') || rel.starts_with('\\') || rel.starts_with('/') {
        return None;
    }
    let mut candidate = root.to_path_buf();
    for part in rel.replace('/', "\\").split('\\') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return None;
        }
        candidate.push(part);
    }
    let ext = candidate
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())?;
    if !ART_EXTS.contains(&ext.as_str()) {
        return None;
    }
    if candidate.is_file() {
        return Some(candidate);
    }
    if let (Some(parent), Some(name)) = (candidate.parent(), candidate.file_name()) {
        return find_file_case_insensitive(parent, &name.to_string_lossy());
    }
    None
}

fn find_largest_image(root: &Path) -> Option<PathBuf> {
    let mut best: Option<(u64, PathBuf)> = None;
    if let Ok(rd) = fs::read_dir(root) {
        for entry in rd.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(ext) = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
            else {
                continue;
            };
            if !ART_EXTS.contains(&ext.as_str()) {
                continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if (1024..=MAX_ART_BYTES).contains(&size) {
                if best.as_ref().map(|(s, _)| size > *s).unwrap_or(true) {
                    best = Some((size, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn cache_artwork_file(
    artwork_root: &Path,
    title_id: &str,
    slot: &str,
    src: &Path,
) -> Option<PathBuf> {
    let meta = fs::metadata(src).ok()?;
    if meta.len() == 0 || meta.len() > MAX_ART_BYTES {
        return None;
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let dir = artwork_root.join(title_id);
    fs::create_dir_all(&dir).ok()?;
    let dst = dir.join(format!("{slot}.{ext}"));
    if !dst.is_file()
        || fs::metadata(&dst).map(|m| m.len()).unwrap_or(0) != meta.len()
    {
        fs::copy(src, &dst).ok()?;
    }
    Some(dst)
}

fn find_cached_slot(artwork_root: &Path, title_id: &str, slot: &str) -> Option<PathBuf> {
    let dir = artwork_root.join(title_id);
    for ext in ART_EXTS {
        let p = dir.join(format!("{slot}.{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn mime_for_path(p: &Path) -> &'static str {
    match p
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        _ => "image/png",
    }
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if i + 1 < bytes.len() {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if i + 2 < bytes.len() {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
        i += 3;
    }
    out
}

pub fn load_artwork_payload(artwork_root: &Path, title_id: &str) -> ArtworkPayload {
    let to_data_url = |p: PathBuf| -> Option<String> {
        let bytes = fs::read(&p).ok()?;
        let mime = mime_for_path(&p);
        Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
    };

    let hero = find_cached_slot(artwork_root, title_id, "hero").and_then(to_data_url);
    let poster = find_cached_slot(artwork_root, title_id, "poster").and_then(to_data_url);

    ArtworkPayload {
        title_id: title_id.to_string(),
        hero_data_url: hero,
        poster_data_url: poster,
    }
}

pub fn discover_game_at(input: &Path, artwork_root: &Path) -> Result<DiscoveredGame, String> {
    let root = find_manifest_root(input).ok_or_else(|| {
        format!(
            "No MicrosoftGame.Config, appxmanifest.xml, or game_scarlett_master.exe found in {}",
            input.display()
        )
    })?;

    let mut title_id = String::new();
    let mut version = String::new();
    let mut title: Option<String> = None;
    let mut publisher = String::new();
    let mut exe_name = "game_scarlett_master.exe".to_string();
    let mut splash_rel: Option<String> = None;
    let mut poster_rels: Vec<String> = Vec::new();

    if let Some(cfg_path) = find_file_case_insensitive(&root, "MicrosoftGame.Config")
        && let Ok(raw) = fs::read_to_string(&cfg_path)
    {
        let xml = strip_xml_comments(&raw);
        if let Some(tid) = extract_tag_text(&xml, "TitleId") {
            title_id = tid.to_ascii_uppercase();
        }
        if let Some(v) = extract_attr(&xml, Some("Identity"), "Version") {
            version = v;
        }
        if let Some(e) = extract_attr(&xml, Some("Executable"), "Name") {
            exe_name = e;
        }
        title = clean_display_name(
            extract_attr(&xml, Some("ShellVisuals"), "DefaultDisplayName"),
            &exe_name,
        )
        .or_else(|| {
            clean_display_name(
                extract_attr(&xml, Some("Executable"), "OverrideDisplayName"),
                &exe_name,
            )
        });
        if let Some(p) = extract_attr(&xml, Some("ShellVisuals"), "PublisherDisplayName") {
            publisher = p;
        }
        splash_rel = extract_attr(&xml, Some("ShellVisuals"), "SplashScreenImage");
        for attr in ["Square480x480Logo", "Square150x150Logo", "StoreLogo", "Square44x44Logo"] {
            if let Some(val) = extract_attr(&xml, Some("ShellVisuals"), attr) {
                poster_rels.push(val);
            }
        }
    }

    if let Some(appx_path) = find_file_case_insensitive(&root, "appxmanifest.xml")
        && let Ok(raw) = fs::read_to_string(&appx_path)
    {
        let xml = strip_xml_comments(&raw);
        if title_id.is_empty()
            && let Some(proto) = extract_attr(&xml, Some("uap:Protocol"), "Name")
            && let Some(tid) = proto.strip_prefix("ms-xbl-")
        {
            title_id = tid.to_ascii_uppercase();
        }
        if version.is_empty()
            && let Some(v) = extract_attr(&xml, Some("Identity"), "Version")
        {
            version = v;
        }
        if title.is_none() {
            title = clean_display_name(extract_tag_text(&xml, "DisplayName"), &exe_name)
                .or_else(|| {
                    clean_display_name(
                        extract_attr(&xml, Some("uap:VisualElements"), "DisplayName"),
                        &exe_name,
                    )
                });
        }
        if publisher.is_empty()
            && let Some(p) = extract_tag_text(&xml, "PublisherDisplayName")
        {
            publisher = p;
        }
        if splash_rel.is_none() {
            splash_rel = extract_attr(&xml, Some("uap:SplashScreen"), "Image");
        }
        if poster_rels.is_empty() {
            for (elem, attr) in [
                ("uap:DefaultTile", "Wide310x150Logo"),
                ("uap:VisualElements", "Square150x150Logo"),
                ("uap:VisualElements", "Square44x44Logo"),
            ] {
                if let Some(val) = extract_attr(&xml, Some(elem), attr) {
                    poster_rels.push(val);
                }
            }
            if let Some(logo) = extract_tag_text(&xml, "Logo") {
                poster_rels.push(logo);
            }
        }
    }

    let exe_path = find_file_case_insensitive(&root, &exe_name)
        .or_else(|| find_file_case_insensitive(&root, "game_scarlett_master.exe"))
        .ok_or_else(|| format!("Executable '{exe_name}' not found inside {}", root.display()))?;

    let final_exe_name = exe_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&exe_name)
        .to_string();

    if title_id.is_empty() {
        title_id = "UNKNOWN".to_string();
    }

    let final_title = title
        .or_else(|| {
            let folder_name = root.file_name()?.to_str()?.replace('_', " ");
            clean_display_name(Some(folder_name), &final_exe_name)
        })
        .unwrap_or_else(|| "Unknown Game".to_string());

    let mut found_dlls = Vec::new();
    let mut missing_dlls = Vec::new();
    for dll in COMPANION_DLLS {
        if find_file_case_insensitive(&root, dll).is_some() {
            found_dlls.push((*dll).to_string());
        } else {
            missing_dlls.push((*dll).to_string());
        }
    }

    let hero_src = splash_rel
        .as_deref()
        .and_then(|rel| resolve_art_asset(&root, rel))
        .or_else(|| find_largest_image(&root));

    let poster_src = poster_rels
        .iter()
        .find_map(|rel| resolve_art_asset(&root, rel))
        .or_else(|| hero_src.clone());

    let hero_cached_path = hero_src
        .as_deref()
        .and_then(|s| cache_artwork_file(artwork_root, &title_id, "hero", s))
        .map(|p| p.display().to_string())
        .unwrap_or_default();

    let poster_cached_path = poster_src
        .as_deref()
        .and_then(|s| cache_artwork_file(artwork_root, &title_id, "poster", s))
        .map(|p| p.display().to_string())
        .unwrap_or_default();

    Ok(DiscoveredGame {
        root_dir: strip_verbatim(&root.display().to_string()),
        exe_path: strip_verbatim(&exe_path.display().to_string()),
        title: final_title,
        publisher,
        title_id,
        version,
        missing_dlls,
        found_dlls,
        hero_cached_path,
        poster_cached_path,
    })
}
