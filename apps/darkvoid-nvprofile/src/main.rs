// Ported from `upstream/vodka-src/crates/larp-gpu/src/nvprofile.rs` and
// `upstream/kelvaroq-src/launcher/src/launcher/NvProfile.cs`.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::c_void;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use darkvoid_config::EngineExitCode;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

// NVAPI DRS function IDs for `nvapi_QueryInterface`.
const CREATE_SESSION: u32 = 0x0694_D52E;
const DESTROY_SESSION: u32 = 0xDAD9_CFF8;
const LOAD_SETTINGS: u32 = 0x375D_BD6B;
const SAVE_SETTINGS: u32 = 0xFCBC_7E14;
const CREATE_PROFILE: u32 = 0xCC17_6068;
const DELETE_PROFILE: u32 = 0x1709_3206;
const FIND_PROFILE_BY_NAME: u32 = 0x7E4A_9A0B;
const CREATE_APPLICATION: u32 = 0x4347_A9DE;
const FIND_APPLICATION_BY_NAME: u32 = 0xEEE5_66B2;
const SET_SETTING: u32 = 0x577D_D202;
const GET_SETTING: u32 = 0x73BF_8338;

/// NVIDIA Driver Settings IDs & recommended DarkVoid values (Kelvaroq `NvProfileTable`).
const SETTING_SHADER_HEAP: u32 = 0x001A_BC0F;
const SHADER_HEAP_1GIB: u32 = 0x4000_0000;
const SETTING_SHADER_CACHE_MIB: u32 = 0x00AC_8497;
const SHADER_CACHE_10GB_MIB: u32 = 0x2800; // 10,240 MiB (10 GB)

const PROFILE_NAME: &str = "DarkVoid";
const DEFAULT_EXE: &str = "darkvoid-engine.exe";

const SETTING_NOT_FOUND: i32 = -160;
const PROFILE_NOT_FOUND: i32 = -163;
const EXECUTABLE_NOT_FOUND: i32 = -166;
const INVALID_USER_PRIVILEGE: i32 = -137;

type Text = [u16; 2048];
type Handle = *mut c_void;

#[repr(C)]
struct Profile {
    version: u32,
    name: Text,
    gpu_support: u32,
    is_predefined: u32,
    applications: u32,
    settings: u32,
}

#[repr(C)]
struct Application {
    version: u32,
    is_predefined: u32,
    name: Text,
    friendly_name: Text,
    launcher: Text,
}

#[repr(C)]
struct Value {
    dword: u32,
    rest: [u8; 4096],
}

#[repr(C)]
struct Setting {
    version: u32,
    name: Text,
    id: u32,
    kind: u32,
    location: u32,
    is_current_predefined: u32,
    is_predefined_valid: u32,
    predefined: Value,
    current: Value,
}

const _: () = assert!(
    size_of::<Profile>() == 4116
        && size_of::<Application>() == 12296
        && size_of::<Setting>() == 12320
);

fn nv_version<T>(v: u32) -> u32 {
    (size_of::<T>() as u32) | (v << 16)
}

fn encode_utf16(s: &str) -> Text {
    let mut out = [0u16; 2048];
    for (dst, src) in out.iter_mut().zip(s.encode_utf16().take(2047)) {
        *dst = src;
    }
    out
}

type QueryFn = unsafe extern "C" fn(u32) -> *mut c_void;

struct NvDrs {
    session: Handle,
    destroy_session: unsafe extern "C" fn(Handle) -> i32,
    load_settings: unsafe extern "C" fn(Handle) -> i32,
    save_settings: unsafe extern "C" fn(Handle) -> i32,
    create_profile: unsafe extern "C" fn(Handle, *mut Profile, *mut Handle) -> i32,
    delete_profile: unsafe extern "C" fn(Handle, Handle) -> i32,
    find_profile: unsafe extern "C" fn(Handle, *const u16, *mut Handle) -> i32,
    create_app: unsafe extern "C" fn(Handle, Handle, *mut Application) -> i32,
    find_app: unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut Application) -> i32,
    set_setting: unsafe extern "C" fn(Handle, Handle, *mut Setting) -> i32,
    get_setting: unsafe extern "C" fn(Handle, Handle, u32, *mut Setting) -> i32,
}

impl NvDrs {
    fn open() -> Result<Self, String> {
        let lib_name: Vec<u16> = "nvapi64.dll\0".encode_utf16().collect();
        let lib = unsafe { LoadLibraryW(lib_name.as_ptr()) };
        if lib.is_null() {
            return Err("nvapi64.dll not found (non-NVIDIA GPU or missing driver)".into());
        }
        let q_ptr = unsafe { GetProcAddress(lib, b"nvapi_QueryInterface\0".as_ptr()) };
        let Some(q_ptr) = q_ptr else {
            return Err("nvapi_QueryInterface export missing".into());
        };
        let query: QueryFn = unsafe { std::mem::transmute(q_ptr) };

        macro_rules! load {
            ($id:expr, $ty:ty) => {{
                let p = unsafe { query($id) };
                if p.is_null() {
                    return Err(format!("NVAPI DRS function 0x{:08X} unavailable", $id));
                }
                unsafe { std::mem::transmute::<*mut c_void, $ty>(p) }
            }};
        }

        let create_session = load!(CREATE_SESSION, unsafe extern "C" fn(*mut Handle) -> i32);
        let destroy_session = load!(DESTROY_SESSION, unsafe extern "C" fn(Handle) -> i32);
        let load_settings = load!(LOAD_SETTINGS, unsafe extern "C" fn(Handle) -> i32);
        let save_settings = load!(SAVE_SETTINGS, unsafe extern "C" fn(Handle) -> i32);
        let create_profile = load!(
            CREATE_PROFILE,
            unsafe extern "C" fn(Handle, *mut Profile, *mut Handle) -> i32
        );
        let delete_profile = load!(DELETE_PROFILE, unsafe extern "C" fn(Handle, Handle) -> i32);
        let find_profile = load!(
            FIND_PROFILE_BY_NAME,
            unsafe extern "C" fn(Handle, *const u16, *mut Handle) -> i32
        );
        let create_app = load!(
            CREATE_APPLICATION,
            unsafe extern "C" fn(Handle, Handle, *mut Application) -> i32
        );
        let find_app = load!(
            FIND_APPLICATION_BY_NAME,
            unsafe extern "C" fn(Handle, *const u16, *mut Handle, *mut Application) -> i32
        );
        let set_setting = load!(
            SET_SETTING,
            unsafe extern "C" fn(Handle, Handle, *mut Setting) -> i32
        );
        let get_setting = load!(
            GET_SETTING,
            unsafe extern "C" fn(Handle, Handle, u32, *mut Setting) -> i32
        );

        let mut session: Handle = std::ptr::null_mut();
        let st = unsafe { create_session(&mut session) };
        if st != 0 {
            return Err(format!("NvAPI_DRS_CreateSession failed ({st})"));
        }
        let st = unsafe { load_settings(session) };
        if st != 0 {
            unsafe { destroy_session(session) };
            return Err(format!("NvAPI_DRS_LoadSettings failed ({st})"));
        }
        Ok(Self {
            session,
            destroy_session,
            load_settings,
            save_settings,
            create_profile,
            delete_profile,
            find_profile,
            create_app,
            find_app,
            set_setting,
            get_setting,
        })
    }

    fn find_profile_by_name(&self, name: &str) -> Result<Option<Handle>, i32> {
        let wide = encode_utf16(name);
        let mut h: Handle = std::ptr::null_mut();
        let st = unsafe { (self.find_profile)(self.session, wide.as_ptr(), &mut h) };
        match st {
            0 => Ok(Some(h)),
            PROFILE_NOT_FOUND => Ok(None),
            other => Err(other),
        }
    }

    fn get_dword(&self, profile: Handle, id: u32) -> Result<Option<u32>, i32> {
        let mut s: Setting = unsafe { std::mem::zeroed() };
        s.version = nv_version::<Setting>(1);
        let st = unsafe { (self.get_setting)(self.session, profile, id, &mut s) };
        match st {
            0 => Ok(Some(s.current.dword)),
            SETTING_NOT_FOUND => Ok(None),
            other => Err(other),
        }
    }

    fn set_dword(&self, profile: Handle, id: u32, value: u32) -> Result<(), i32> {
        let mut s: Setting = unsafe { std::mem::zeroed() };
        s.version = nv_version::<Setting>(1);
        s.id = id;
        s.kind = 0; // NVDRS_DWORD_TYPE
        s.current.dword = value;
        let st = unsafe { (self.set_setting)(self.session, profile, &mut s) };
        if st == 0 { Ok(()) } else { Err(st) }
    }
}

impl Drop for NvDrs {
    fn drop(&mut self) {
        let _ = self.load_settings;
        unsafe { (self.destroy_session)(self.session) };
    }
}

#[derive(Debug, Parser)]
#[command(name = "darkvoid-nvprofile", about = "Manage the dedicated DarkVoid NVIDIA driver profile")]
struct Cli {
    #[arg(long, default_value = DEFAULT_EXE)]
    exe: String,
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Inspect the current DarkVoid NVIDIA driver profile (read-only).
    Status,
    /// Create/update the DarkVoid profile (1 GiB shader heap, 10 GB shader cache cap).
    Apply,
    /// Delete the DarkVoid NVIDIA driver profile.
    Remove,
    /// Rotate oversized NVIDIA DXCache files to `.old` (8/16/32 GB by RAM) and purge `.old` >7 days.
    Dxcache {
        /// Report actions without modifying or deleting any files.
        #[arg(long)]
        dry_run: bool,
        /// Override system RAM in GiB for threshold selection (auto-detected via GlobalMemoryStatusEx when omitted).
        #[arg(long)]
        ram_gb: Option<u64>,
        /// Optional explicit DXCache directory (defaults to `%LOCALAPPDATA%\NVIDIA\DXCache`).
        #[arg(long)]
        dir: Option<std::path::PathBuf>,
    },
}

/// Detect installed physical RAM via Win32 `GlobalMemoryStatusEx` (rounded to nearest GiB).
fn detect_system_ram_gb() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut mem) };
    if ok == 0 || mem.ullTotalPhys == 0 {
        return 32; // Safe conservative fallback
    }
    let gib = 1024u64 * 1024 * 1024;
    ((mem.ullTotalPhys + (gib / 2)) / gib).max(1)
}

fn dxcache_threshold_bytes(ram_gb: u64) -> u64 {
    let gb = 1024u64 * 1024 * 1024;
    if ram_gb <= 16 {
        8 * gb
    } else if ram_gb <= 32 {
        16 * gb
    } else {
        32 * gb
    }
}

fn run_dxcache_trim(dry_run: bool, ram_gb_opt: Option<u64>, dir: Option<std::path::PathBuf>) -> ExitCode {
    let (ram_gb, ram_source) = match ram_gb_opt {
        Some(v) => (v, "override"),
        None => (detect_system_ram_gb(), "auto"),
    };
    let Some(cache_dir) = dir.or_else(|| {
        std::env::var_os("LOCALAPPDATA")
            .map(|b| std::path::PathBuf::from(b).join("NVIDIA").join("DXCache"))
    }) else {
        eprintln!("darkvoid-nvprofile: LOCALAPPDATA not set");
        return ExitCode::from(EngineExitCode::StartupError.as_u8());
    };
    let threshold = dxcache_threshold_bytes(ram_gb);
    let seven_days = std::time::Duration::from_secs(7 * 24 * 60 * 60);
    let now = std::time::SystemTime::now();
    let mut rotated = 0usize;
    let mut purged = 0usize;
    if let Ok(entries) = std::fs::read_dir(&cache_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if p.extension().and_then(|e| e.to_str()) == Some("old") {
                if let Ok(modified) = meta.modified()
                    && let Ok(age) = now.duration_since(modified)
                    && age > seven_days
                {
                    if dry_run {
                        println!("[dry-run] would delete stale {}", p.display());
                    } else if std::fs::remove_file(&p).is_ok() {
                        purged += 1;
                    }
                }
            } else if meta.len() > threshold {
                let mut old_name = p.as_os_str().to_os_string();
                old_name.push(".old");
                let dst = std::path::PathBuf::from(old_name);
                if dry_run {
                    println!("[dry-run] would rotate {} -> {}", p.display(), dst.display());
                } else if std::fs::rename(&p, &dst).is_ok() {
                    rotated += 1;
                }
            }
        }
    }
    println!(
        "darkvoid-nvprofile dxcache: dir={} ram_gb={ram_gb} ({ram_source}) threshold_gb={} dry_run={dry_run} rotated={rotated} purged={purged}",
        cache_dir.display(),
        threshold / (1024 * 1024 * 1024)
    );
    ExitCode::from(EngineExitCode::Normal.as_u8())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Command::Dxcache { dry_run, ram_gb, dir } = cli.cmd {
        return run_dxcache_trim(dry_run, ram_gb, dir);
    }
    let drs = match NvDrs::open() {
        Ok(d) => d,
        Err(msg) => {
            eprintln!("darkvoid-nvprofile: {msg}");
            return ExitCode::from(EngineExitCode::Normal.as_u8());
        }
    };

    match cli.cmd {
        Command::Status => {
            match drs.find_profile_by_name(PROFILE_NAME) {
                Ok(Some(p)) => {
                    let heap = drs.get_dword(p, SETTING_SHADER_HEAP).ok().flatten();
                    let cache = drs.get_dword(p, SETTING_SHADER_CACHE_MIB).ok().flatten();
                    println!(
                        "profile={PROFILE_NAME} present=true shader_heap={:?} (target 0x{SHADER_HEAP_1GIB:08X}) cache_mib={:?} (target 0x{SHADER_CACHE_10GB_MIB:04X})",
                        heap, cache
                    );
                }
                Ok(None) => {
                    println!(
                        "profile={PROFILE_NAME} present=false target_shader_heap=1024MiB target_cache_cap=10GB"
                    );
                }
                Err(st) => {
                    eprintln!("darkvoid-nvprofile: lookup failed ({st})");
                    return ExitCode::from(EngineExitCode::StartupError.as_u8());
                }
            }
            ExitCode::from(EngineExitCode::Normal.as_u8())
        }
        Command::Apply => {
            let profile = match drs.find_profile_by_name(PROFILE_NAME) {
                Ok(Some(p)) => p,
                Ok(None) => {
                    let mut pdesc: Profile = unsafe { std::mem::zeroed() };
                    pdesc.version = nv_version::<Profile>(1);
                    pdesc.name = encode_utf16(PROFILE_NAME);
                    let mut handle: Handle = std::ptr::null_mut();
                    let st = unsafe { (drs.create_profile)(drs.session, &mut pdesc, &mut handle) };
                    if st != 0 {
                        return map_nvapi_err("create profile", st);
                    }
                    handle
                }
                Err(st) => return map_nvapi_err("find profile", st),
            };

            let wide_exe = encode_utf16(&cli.exe);
            let mut app: Application = unsafe { std::mem::zeroed() };
            app.version = nv_version::<Application>(1);
            let mut owner: Handle = std::ptr::null_mut();
            let find_st = unsafe { (drs.find_app)(drs.session, wide_exe.as_ptr(), &mut owner, &mut app) };
            if find_st == EXECUTABLE_NOT_FOUND {
                let mut new_app: Application = unsafe { std::mem::zeroed() };
                new_app.version = nv_version::<Application>(1);
                new_app.name = wide_exe;
                new_app.friendly_name = encode_utf16("DarkVoid Engine");
                let st = unsafe { (drs.create_app)(drs.session, profile, &mut new_app) };
                if st != 0 {
                    return map_nvapi_err("attach executable", st);
                }
            }

            if let Err(st) = drs.set_dword(profile, SETTING_SHADER_HEAP, SHADER_HEAP_1GIB) {
                return map_nvapi_err("set shader heap", st);
            }
            if let Err(st) = drs.set_dword(profile, SETTING_SHADER_CACHE_MIB, SHADER_CACHE_10GB_MIB) {
                return map_nvapi_err("set shader cache cap", st);
            }
            let st = unsafe { (drs.save_settings)(drs.session) };
            if st != 0 {
                return map_nvapi_err("save settings", st);
            }
            println!(
                "darkvoid-nvprofile: applied {PROFILE_NAME} (shader_heap=1024 MiB, cache_cap=10 GB, exe={})",
                cli.exe
            );
            ExitCode::from(EngineExitCode::Normal.as_u8())
        }
        Command::Remove => {
            match drs.find_profile_by_name(PROFILE_NAME) {
                Ok(Some(p)) => {
                    let st = unsafe { (drs.delete_profile)(drs.session, p) };
                    if st != 0 {
                        return map_nvapi_err("delete profile", st);
                    }
                    let save_st = unsafe { (drs.save_settings)(drs.session) };
                    if save_st != 0 {
                        return map_nvapi_err("save settings", save_st);
                    }
                    println!("darkvoid-nvprofile: removed profile {PROFILE_NAME}");
                }
                Ok(None) => println!("darkvoid-nvprofile: profile {PROFILE_NAME} not present"),
                Err(st) => return map_nvapi_err("find profile", st),
            }
            ExitCode::from(EngineExitCode::Normal.as_u8())
        }
        Command::Dxcache { .. } => unreachable!("handled before NVAPI init"),
    }
}

fn map_nvapi_err(step: &str, status: i32) -> ExitCode {
    if status == INVALID_USER_PRIVILEGE {
        eprintln!("darkvoid-nvprofile: {step} requires administrator privileges (NVAPI -137)");
        return ExitCode::from(EngineExitCode::UnsupportedPc.as_u8());
    }
    eprintln!("darkvoid-nvprofile: {step} failed (NVAPI status {status})");
    ExitCode::from(EngineExitCode::StartupError.as_u8())
}
