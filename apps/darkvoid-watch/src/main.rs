// Ported from `upstream/kelvaroq-src/engine/apps/kelvaroq-engine/src/bin/kelvaroq-watch.rs`
// and `upstream/kelvaroq-src/engine/crates/kelvaroq-base/src/last_state.rs`
// SPDX-License-Identifier: GPL-3.0-or-later

#![cfg_attr(not(test), windows_subsystem = "windows")]

use std::ffi::c_void;
use std::process::ExitCode;
use std::ptr::null_mut;

use darkvoid_config::EngineExitCode;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::SystemInformation::{GetSystemTime, GetTickCount64};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, PROCESS_VM_READ, TerminateProcess, WaitForSingleObject,
};

const LOOK_MS: u32 = 250;
const DEADLINE: u64 = (1 << 56) - 1;

/// Shared memory block format matching Kelvaroq's `last_state` (`KVLS` v1).
mod last_state {
    pub const BYTES: usize = 4096;
    pub const HEADER: usize = 4 + 4 + 8 + 4 + 4;
    pub const TEXT_BYTES: usize = BYTES - HEADER;
    pub const MAGIC: u32 = u32::from_le_bytes(*b"KVLS");
    pub const VERSION: u32 = 1;

    pub fn read(bytes: &[u8]) -> Option<(u64, String)> {
        if bytes.len() < BYTES {
            return None;
        }
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or_default());
        if word(0) != MAGIC || word(4) != VERSION {
            return None;
        }
        let sequence = u64::from_le_bytes(bytes[8..16].try_into().unwrap_or_default());
        if sequence % 2 == 1 {
            return None;
        }
        let len = (word(16) as usize).min(TEXT_BYTES);
        Some((
            sequence,
            String::from_utf8_lossy(&bytes[HEADER..HEADER + len]).into_owned(),
        ))
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let pid = args.next().and_then(|a| a.parse::<u32>().ok());
    let at = args
        .next()
        .and_then(|a| usize::from_str_radix(a.trim_start_matches("0x"), 16).ok());
    let (Some(pid), Some(at)) = (pid, at) else {
        return ExitCode::from(EngineExitCode::UnsupportedPc.as_u8());
    };
    let (mut logs, mut state) = (None, None);
    for arg in args {
        match arg.strip_prefix("state=") {
            Some(a) => state = usize::from_str_radix(a.trim_start_matches("0x"), 16).ok(),
            None => logs = Some(std::path::PathBuf::from(arg)),
        }
    }
    let run = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE
                | PROCESS_TERMINATE
                | PROCESS_VM_READ
                | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if run.is_null() {
        return ExitCode::from(EngineExitCode::StartupError.as_u8());
    }
    let mut last = None;
    let stopping = watch(run, at, state, &mut last);
    let mut code = 0u32;
    let ended = unsafe { GetExitCodeProcess(run, &mut code) } != 0;
    if let (Some(logs), true, false) = (logs, ended, stopping)
        && let Some((stem, body)) =
            unreported(code, &now_utc(), last.as_ref().map(|l: &Last| (l.text.as_str(), l.age_ms())))
    {
        let _ = std::fs::write(logs.join(format!("{stem}.txt")), body);
    }
    unsafe { CloseHandle(run) };
    ExitCode::from(EngineExitCode::Normal.as_u8())
}

struct Last {
    text: String,
    at_ms: u64,
}

impl Last {
    fn age_ms(&self) -> u64 {
        unsafe { GetTickCount64() }.saturating_sub(self.at_ms)
    }
}

fn watch(run: HANDLE, at: usize, state: Option<usize>, last: &mut Option<Last>) -> bool {
    let mut stopping = false;
    while unsafe { WaitForSingleObject(run, LOOK_MS) } == WAIT_TIMEOUT {
        if let Some(state_addr) = state
            && let Some(text) = read_last_state(run, state_addr)
        {
            *last = Some(Last {
                text,
                at_ms: unsafe { GetTickCount64() },
            });
        }
        let Some(word) = stop_word(run, at) else {
            continue;
        };
        stopping = word != 0;
        if word == 0 {
            continue;
        }
        if unsafe { GetTickCount64() } >= word & DEADLINE {
            let exit_code = (word >> 56) as u32;
            let mapped = match exit_code {
                0..=6 => exit_code,
                _ => u32::from(EngineExitCode::Hang.as_u8()),
            };
            unsafe { TerminateProcess(run, mapped) };
            return true;
        }
    }
    stopping
}

fn stop_word(run: HANDLE, at: usize) -> Option<u64> {
    let read = || {
        let mut word = 0u64;
        let ok = unsafe {
            ReadProcessMemory(
                run,
                at as *const c_void,
                (&raw mut word).cast(),
                size_of::<u64>(),
                null_mut(),
            )
        } != 0;
        ok.then_some(word)
    };
    let first = read()?;
    (read()? == first).then_some(first)
}

fn read_last_state(run: HANDLE, at: usize) -> Option<String> {
    let mut bytes = vec![0u8; last_state::BYTES];
    let ok = unsafe {
        ReadProcessMemory(
            run,
            at as *const c_void,
            bytes.as_mut_ptr().cast(),
            bytes.len(),
            null_mut(),
        )
    } != 0;
    if !ok {
        return None;
    }
    last_state::read(&bytes)
        .map(|(_, text)| text)
        .filter(|t| !t.is_empty())
}

fn now_utc() -> [u16; 6] {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetSystemTime(&mut t) };
    [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond]
}

fn unreported(code: u32, at: &[u16; 6], state: Option<(&str, u64)>) -> Option<(String, String)> {
    const CONTROL_C: u32 = 0xC000_013A;
    if code < 0xC000_0000 || code == CONTROL_C {
        return None;
    }
    let (cause, what) = match code {
        0xC000_0409 => (
            "crash",
            "a fast fail: a library ended the process itself (e.g., shader compiler OOM)",
        ),
        0xC000_00FD => ("crash", "a stack overflow"),
        0xC000_0005 => ("crash", "an access violation"),
        0xC000_0142 => ("crash", "a library that failed to start"),
        0xC000_012D => ("out-of-memory", "the system's commit limit reached"),
        0xC000_0017 => ("out-of-memory", "memory refused by the system"),
        _ => ("crash", "an exception"),
    };
    let [y, mo, d, h, mi, s] = *at;
    let stem = format!("crash-{y:04}{mo:02}{d:02}-{h:02}{mi:02}{s:02}");
    let mut text = format!(
        "cause: {cause}\ncode: 0x{code:08X}\ntime: {y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z\n\
         summary: The game ended at once, without its own report: Windows stopped it with code \
         0x{code:08X}, {what}.\nwritten by: darkvoid-watch (no backtrace, no minidump; inspect engine.log).\n"
    );
    if let Some((state, ms)) = state {
        text.push_str(&format!(
            "engine state: as the engine left it, read {ms} ms before the end:\n"
        ));
        for line in state.lines() {
            text.push_str("  ");
            text.push_str(line);
            text.push('\n');
        }
    }
    Some((stem, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_state_parses_valid_kvls_block() {
        let mut buf = vec![0u8; last_state::BYTES];
        buf[0..4].copy_from_slice(&last_state::MAGIC.to_le_bytes());
        buf[4..8].copy_from_slice(&last_state::VERSION.to_le_bytes());
        buf[8..16].copy_from_slice(&4u64.to_le_bytes()); // even = quiescent
        let msg = b"frame=1234";
        buf[16..20].copy_from_slice(&(msg.len() as u32).to_le_bytes());
        buf[last_state::HEADER..last_state::HEADER + msg.len()].copy_from_slice(msg);
        assert_eq!(last_state::read(&buf), Some((4, "frame=1234".to_string())));
    }

    #[test]
    fn unreported_maps_commit_limit_to_oom() {
        let (stem, body) = unreported(0xC000_012D, &[2026, 12, 22, 16, 0, 0], None).unwrap();
        assert_eq!(stem, "crash-20261222-160000");
        assert!(body.contains("cause: out-of-memory"));
        assert!(body.contains("darkvoid-watch"));
    }
}
