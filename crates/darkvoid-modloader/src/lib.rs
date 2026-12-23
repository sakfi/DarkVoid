//! DarkVoid proxy-free mod & script-hook loader contract.
//!
//! Implements Kelvaroq's explicit C ABI (`darkvoid_on_title_mapped`, alias-compatible with
//! `kelvaroq_on_title_mapped`), strict load ordering, per-game override lists, non-destructive
//! `removed/` folder staging, and conflict detection (32-bit DLLs, stray proxy DLLs, ReShade).

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// C ABI struct passed to script hooks (layout matches Kelvaroq's `KelvaroqTitleInfo` v1).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct DarkVoidTitleInfo {
    pub struct_size: u32,
    pub version: u32,
    pub image_base: *mut c_void,
    pub image_size: u64,
    pub exe_path: *const u16,
}

pub type TitleMappedFn = unsafe extern "C" fn(info: *const DarkVoidTitleInfo) -> i32;

/// Primary and alias export symbol names accepted for DarkVoid script hooks.
pub const PRIMARY_HOOK_EXPORT: &str = "darkvoid_on_title_mapped";
pub const ALIAS_HOOK_EXPORT: &str = "kelvaroq_on_title_mapped";

/// Proxy DLL names refused to prevent fragile DLL-hijack chains (`dinput8`, `winmm`, `xinput1_4`, etc.).
pub const REFUSED_PROXY_DLLS: &[&str] = &[
    "dinput8.dll",
    "winmm.dll",
    "version.dll",
    "dsound.dll",
    "xinput1_4.dll",
    "xinput1_3.dll",
    "dxgi.dll",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModKind {
    /// Plain x64 DLL loaded in order before title code (`DllMain` only).
    Mod,
    /// Script hook DLL exporting `darkvoid_on_title_mapped` (or `kelvaroq_on_title_mapped`).
    ScriptHook,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModEntry {
    pub name: String,
    pub path: PathBuf,
    pub kind: ModKind,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModConfig {
    pub common: Vec<ModEntry>,
    pub per_game: HashMap<String, Vec<ModEntry>>,
}

impl ModConfig {
    /// Returns the effective ordered list of enabled entries for a given game key.
    pub fn effective_list(&self, game_key: Option<&str>) -> Vec<&ModEntry> {
        let source = game_key
            .and_then(|k| self.per_game.get(k))
            .unwrap_or(&self.common);
        source.iter().filter(|m| m.enabled).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConflictReason {
    #[error("proxy DLL refused ({0}); use a DarkVoid script hook instead")]
    ProxyDll(String),
    #[error("ReShade or add-on refused ({0})")]
    ReShade(String),
    #[error("32-bit or non-x64 PE binary refused ({0})")]
    NonX64Pe(String),
    #[error("unsupported file extension ({0}); only .dll files are loaded directly")]
    UnsupportedExtension(String),
}

/// Inspects filename/extension (and PE header when present on disk) to detect disallowed mods.
pub fn check_conflicts(path: &Path) -> Result<(), ConflictReason> {
    let fname = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    if fname.ends_with(".addon") || fname.ends_with(".addon64") || fname.contains("reshade") {
        return Err(ConflictReason::ReShade(fname));
    }
    if REFUSED_PROXY_DLLS.contains(&fname.as_str()) {
        return Err(ConflictReason::ProxyDll(fname));
    }
    if !fname.ends_with(".dll") {
        return Err(ConflictReason::UnsupportedExtension(fname));
    }

    if path.is_file() {
        let bytes = fs::read(path).unwrap_or_default();
        if !bytes.is_empty() && !is_pe_x64(&bytes) {
            return Err(ConflictReason::NonX64Pe(fname));
        }
    }
    Ok(())
}

/// Minimal PE32+ (AMD64 / x64) machine check without external dependencies.
pub fn is_pe_x64(bytes: &[u8]) -> bool {
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return false;
    }
    let pe_off = u32::from_le_bytes([bytes[0x3c], bytes[0x3d], bytes[0x3e], bytes[0x3f]]) as usize;
    if bytes.len() < pe_off + 6 || &bytes[pe_off..pe_off + 4] != b"PE\0\0" {
        return false;
    }
    let machine = u16::from_le_bytes([bytes[pe_off + 4], bytes[pe_off + 5]]);
    machine == 0x8664 // IMAGE_FILE_MACHINE_AMD64
}

/// Moves a mod file into `<mods_dir>/removed/` non-destructively (Kelvaroq pattern).
pub fn move_to_removed(mods_dir: &Path, mod_file: &str) -> anyhow::Result<PathBuf> {
    let src = mods_dir.join(mod_file);
    let removed_dir = mods_dir.join("removed");
    fs::create_dir_all(&removed_dir)?;
    let dst = removed_dir.join(mod_file);
    fs::rename(&src, &dst)?;
    Ok(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_proxy_dlls_and_reshade() {
        assert!(matches!(
            check_conflicts(Path::new("dinput8.dll")),
            Err(ConflictReason::ProxyDll(_))
        ));
        assert!(matches!(
            check_conflicts(Path::new("winmm.dll")),
            Err(ConflictReason::ProxyDll(_))
        ));
        assert!(matches!(
            check_conflicts(Path::new("ReShade64.dll")),
            Err(ConflictReason::ReShade(_))
        ));
        assert!(matches!(
            check_conflicts(Path::new("shader.addon64")),
            Err(ConflictReason::ReShade(_))
        ));
        assert!(matches!(
            check_conflicts(Path::new("script.asi")),
            Err(ConflictReason::UnsupportedExtension(_))
        ));
        assert!(check_conflicts(Path::new("my_hook.dll")).is_ok());
    }

    #[test]
    fn pe_x64_header_check() {
        let mut pe64 = vec![0u8; 0x80];
        pe64[0..2].copy_from_slice(b"MZ");
        pe64[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        pe64[0x40..0x44].copy_from_slice(b"PE\0\0");
        pe64[0x44..0x46].copy_from_slice(&0x8664u16.to_le_bytes());
        assert!(is_pe_x64(&pe64));

        pe64[0x44..0x46].copy_from_slice(&0x014cu16.to_le_bytes()); // x86
        assert!(!is_pe_x64(&pe64));
    }

    #[test]
    fn per_game_override_takes_precedence() {
        let mut cfg = ModConfig::default();
        cfg.common.push(ModEntry {
            name: "common_a".into(),
            path: PathBuf::from("common_a.dll"),
            kind: ModKind::Mod,
            enabled: true,
        });
        cfg.per_game.insert(
            "7952987A".into(),
            vec![ModEntry {
                name: "game_only".into(),
                path: PathBuf::from("game_only.dll"),
                kind: ModKind::ScriptHook,
                enabled: true,
            }],
        );
        assert_eq!(cfg.effective_list(None)[0].name, "common_a");
        assert_eq!(cfg.effective_list(Some("7952987A"))[0].name, "game_only");
    }

    #[test]
    fn non_destructive_move_to_removed() {
        let dir = std::env::temp_dir().join(format!("darkvoid_mod_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("sample.dll"), b"stub").unwrap();
        let moved = move_to_removed(&dir, "sample.dll").unwrap();
        assert!(moved.exists());
        assert!(!dir.join("sample.dll").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
