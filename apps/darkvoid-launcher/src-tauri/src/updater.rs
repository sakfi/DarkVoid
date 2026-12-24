use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

#[cfg(windows)]
const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

const REPO: &str = "sakfi/DarkVoid";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgressEvent {
    pub stage: String,
    pub percent: u8,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMode {
    Portable,
    InstalledNsis,
}

impl InstallMode {
    pub fn asset_name(self, version: &str) -> String {
        let v = version.trim().trim_start_matches(['v', 'V']);
        match self {
            Self::Portable => format!("DarkVoid-Portable-v{v}-x64.zip"),
            Self::InstalledNsis => format!("DarkVoid-Setup-v{v}-x64.exe"),
        }
    }
}

pub fn detect_install_mode(exe_dir: &Path) -> InstallMode {
    if exe_dir.join("uninstall.exe").is_file() {
        InstallMode::InstalledNsis
    } else {
        InstallMode::Portable
    }
}

fn silent_ps(script: &str) -> Command {
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn write_update_log(logs_dir: &Path, lines: &[String]) {
    let _ = fs::create_dir_all(logs_dir);
    let _ = fs::write(logs_dir.join("update.log"), lines.join("\n"));
}

fn emit(app: &AppHandle, stage: &str, percent: u8, message: impl Into<String>) {
    let _ = app.emit(
        "update-progress",
        UpdateProgressEvent {
            stage: stage.to_string(),
            percent,
            message: message.into(),
        },
    );
}

fn download_with_progress(
    app: &AppHandle,
    url: &str,
    dest: &Path,
    logs: &mut Vec<String>,
) -> Result<(), String> {
    let url_esc = url.replace('\'', "''");
    let dest_esc = dest.display().to_string().replace('\'', "''");
    let ps = format!(
        r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Net.Http
$client = [System.Net.Http.HttpClient]::new()
$client.DefaultRequestHeaders.UserAgent.ParseAdd('DarkVoid-Launcher')
$resp = $client.GetAsync('{url_esc}', [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
$resp.EnsureSuccessStatusCode() | Out-Null
$total = $resp.Content.Headers.ContentLength
$stream = $resp.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
$out = [System.IO.File]::Create('{dest_esc}')
$buf = New-Object byte[] 65536
$read = 0L
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$lastMs = -200L
while (($n = $stream.Read($buf, 0, $buf.Length)) -gt 0) {{
  $out.Write($buf, 0, $n)
  $read += $n
  if ($total -gt 0 -and ($sw.ElapsedMilliseconds - $lastMs) -ge 100) {{
    $pct = [int][math]::Floor(($read * 100.0) / $total)
    Write-Output "PCT=$pct"
    $lastMs = $sw.ElapsedMilliseconds
  }}
}}
$out.Close(); $stream.Close(); $client.Dispose()
Write-Output 'PCT=100'
"#
    );

    let mut child = silent_ps(&ps)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to launch downloader: {e}"))?;

    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(p) = line.strip_prefix("PCT=")
                && let Ok(pct) = p.trim().parse::<u8>()
            {
                emit(
                    app,
                    "downloading",
                    pct.min(100),
                    format!("Downloading update… {pct}%"),
                );
            }
        }
    }

    let status = child
        .wait()
        .map_err(|e| format!("Failed waiting for download: {e}"))?;
    if !status.success() {
        let mut err_text = String::new();
        if let Some(stderr) = child.stderr.take() {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                err_text.push_str(&line);
                err_text.push(' ');
            }
        }
        let msg = format!("Download failed for {url}: {}", err_text.trim());
        logs.push(msg.clone());
        return Err(msg);
    }
    Ok(())
}

fn parse_expected_sha256(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name.eq_ignore_ascii_case(asset_name) && hash.len() == 64 {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn ps_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn spawn_detached_apply_script(script_path: &Path) -> Result<(u32, &'static str), String> {
    let args = [
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-File",
        &script_path.display().to_string(),
    ];

    let mut cmd = Command::new("powershell.exe");
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        // Do NOT combine DETACHED_PROCESS with CREATE_NO_WINDOW (conflicting Win32 flags).
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB);
    }
    match cmd.spawn() {
        Ok(child) => Ok((child.id(), "breakaway")),
        Err(first_err) => {
            let mut fallback = Command::new("powershell.exe");
            fallback
                .args(args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            #[cfg(windows)]
            {
                fallback.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
            }
            fallback
                .spawn()
                .map(|child| (child.id(), "no-breakaway-fallback"))
                .map_err(|e| {
                    format!("Failed to spawn update helper (breakaway={first_err}; fallback={e})")
                })
        }
    }
}

pub fn install_update(app: &AppHandle, version: &str, logs_dir: &Path) -> Result<(), String> {
    let clean_ver = version.trim().trim_start_matches(['v', 'V']);
    let tag = format!("v{clean_ver}");
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Cannot resolve current exe: {e}"))?;
    let exe_dir = current_exe
        .parent()
        .ok_or_else(|| "Cannot resolve exe directory".to_string())?
        .to_path_buf();
    let mode = detect_install_mode(&exe_dir);
    let asset_name = mode.asset_name(clean_ver);
    let pid = std::process::id();

    let mut logs = vec![
        format!("DarkVoid updater started: target={tag}, mode={mode:?}, asset={asset_name}"),
        format!("Current exe: {}", current_exe.display()),
    ];

    let temp_root = std::env::temp_dir().join("DarkVoidUpdate");
    let work_dir = temp_root.join(&tag);
    let _ = fs::remove_dir_all(&work_dir);
    fs::create_dir_all(&work_dir)
        .map_err(|e| format!("Failed to create temp update dir: {e}"))?;

    let base_url = format!("https://github.com/{REPO}/releases/download/{tag}");
    let sums_url = format!("{base_url}/SHA256SUMS.txt");
    let asset_url = format!("{base_url}/{asset_name}");
    let sums_path = work_dir.join("SHA256SUMS.txt");
    let asset_path = work_dir.join(&asset_name);

    emit(app, "downloading", 0, format!("Downloading {asset_name}…"));
    if let Err(e) = download_with_progress(app, &sums_url, &sums_path, &mut logs) {
        let _ = fs::remove_dir_all(&work_dir);
        write_update_log(logs_dir, &logs);
        emit(app, "error", 0, &e);
        return Err(e);
    }
    if let Err(e) = download_with_progress(app, &asset_url, &asset_path, &mut logs) {
        let _ = fs::remove_dir_all(&work_dir);
        write_update_log(logs_dir, &logs);
        emit(app, "error", 0, &e);
        return Err(e);
    }

    emit(app, "verifying", 100, "Verifying SHA-256 checksum…");
    let sums_text = fs::read_to_string(&sums_path)
        .map_err(|e| format!("Failed to read SHA256SUMS.txt: {e}"))?;
    let expected = parse_expected_sha256(&sums_text, &asset_name).ok_or_else(|| {
        let msg = format!("SHA256SUMS.txt does not contain an entry for {asset_name}");
        logs.push(msg.clone());
        let _ = fs::remove_dir_all(&work_dir);
        write_update_log(logs_dir, &logs);
        emit(app, "error", 0, &msg);
        msg
    })?;
    let actual = crate::deps::sha256_file(&asset_path)?;
    if actual != expected {
        let msg = format!(
            "SHA-256 verification failed for {asset_name}: expected {expected}, got {actual}"
        );
        logs.push(msg.clone());
        let _ = fs::remove_dir_all(&work_dir);
        write_update_log(logs_dir, &logs);
        emit(app, "error", 0, &msg);
        return Err(msg);
    }
    logs.push(format!("SHA-256 OK: {actual}"));

    emit(app, "applying", 100, "Applying update & restarting…");
    let helper_script = temp_root.join("apply-update.ps1");
    let log_file = temp_root.join("update.log");
    let work_q = ps_single_quote(&work_dir.display().to_string());
    let log_q = ps_single_quote(&log_file.display().to_string());
    let target_dir_q = ps_single_quote(&exe_dir.display().to_string());
    let target_exe_q = ps_single_quote(&current_exe.display().to_string());
    let archive_q = ps_single_quote(&asset_path.display().to_string());
    let expected_q = ps_single_quote(&expected);
    let tag_q = ps_single_quote(&tag);

    let script_body = match mode {
        InstallMode::InstalledNsis => format!(
            r#"$ErrorActionPreference = 'Continue'
$TargetDir = {target_dir_q}
$TargetExe = {target_exe_q}
$OldPid = {pid}
$Archive = {archive_q}
$ExpectedSha = {expected_q}
$WorkDir = {work_q}
$LogFile = {log_q}
$Tag = {tag_q}
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $LogFile) | Out-Null
function Log($m) {{ Add-Content -LiteralPath $LogFile -Value ("[{{0}}] $m" -f (Get-Date -Format 'HH:mm:ss')) }}
Log "Starting NSIS update (old PID=$OldPid) -> $Tag target=$TargetDir"
try {{
  Wait-Process -Id $OldPid -Timeout 30 -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 1000
  if (-not (Test-Path -LiteralPath $Archive)) {{ Log "Archive not found (already applied/cleaned); exiting"; exit 0 }}
  $hash = (Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($hash -ne $ExpectedSha) {{ Log "ERROR: SHA-256 mismatch ($hash != $ExpectedSha)"; exit 2 }}
  Log "SHA-256 verified OK: $hash"
  $p = Start-Process -FilePath $Archive -ArgumentList '/S' -Wait -PassThru
  Log "NSIS installer exited with code $($p.ExitCode)"
  Start-Sleep -Milliseconds 400
  $info = Get-Item -LiteralPath $TargetExe -ErrorAction SilentlyContinue
  if ($info) {{ Log "Updated exe: $($info.FullName) LastWriteTime=$($info.LastWriteTime) FileVersion=$($info.VersionInfo.FileVersion)" }}
  $relaunched = Start-Process -FilePath $TargetExe -WorkingDirectory $TargetDir -PassThru
  Log "Relaunched $TargetExe (PID=$($relaunched.Id))"
  Remove-Item -LiteralPath $WorkDir -Recurse -Force -ErrorAction SilentlyContinue
  Log "Cleaned up temp staging folder"
}} catch {{
  Log "ERROR: $($_.Exception.Message)"
  if (Test-Path -LiteralPath $TargetExe) {{ Start-Process -FilePath $TargetExe -WorkingDirectory $TargetDir }}
}}
"#
        ),
        InstallMode::Portable => {
            let ext_dir = temp_root.join("extracted");
            let ext_q = ps_single_quote(&ext_dir.display().to_string());
            format!(
                r#"$ErrorActionPreference = 'Continue'
$TargetDir = {target_dir_q}
$TargetExe = {target_exe_q}
$OldPid = {pid}
$Archive = {archive_q}
$ExpectedSha = {expected_q}
$WorkDir = {work_q}
$ExtDir = {ext_q}
$LogFile = {log_q}
$Tag = {tag_q}
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $LogFile) | Out-Null
function Log($m) {{ Add-Content -LiteralPath $LogFile -Value ("[{{0}}] $m" -f (Get-Date -Format 'HH:mm:ss')) }}
Log "Starting Portable update (old PID=$OldPid) -> $Tag target=$TargetDir"
try {{
  Wait-Process -Id $OldPid -Timeout 30 -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 1000
  if (-not (Test-Path -LiteralPath $Archive)) {{ Log "Archive not found (already applied/cleaned); exiting"; exit 0 }}
  $hash = (Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($hash -ne $ExpectedSha) {{ Log "ERROR: SHA-256 mismatch ($hash != $ExpectedSha)"; exit 2 }}
  Log "SHA-256 verified OK: $hash"
  if (Test-Path -LiteralPath $ExtDir) {{ Remove-Item -LiteralPath $ExtDir -Recurse -Force -ErrorAction SilentlyContinue }}
  New-Item -ItemType Directory -Force -Path $ExtDir | Out-Null
  Expand-Archive -LiteralPath $Archive -DestinationPath $ExtDir -Force
  $foundExe = Get-ChildItem -LiteralPath $ExtDir -Filter 'DarkVoid.exe' -Recurse -File | Select-Object -First 1
  if (-not $foundExe) {{ Log "ERROR: DarkVoid.exe not found inside extracted archive"; exit 3 }}
  $srcRoot = $foundExe.Directory.FullName
  Log "Copying files from $srcRoot -> $TargetDir (skipping data\)"
  foreach ($item in Get-ChildItem -LiteralPath $srcRoot -Force) {{
    if ($item.Name -ieq 'data') {{ continue }}
    Copy-Item -LiteralPath $item.FullName -Destination $TargetDir -Recurse -Force -ErrorAction Stop
    Log "Copied $($item.Name)"
  }}
  $info = Get-Item -LiteralPath $TargetExe -ErrorAction SilentlyContinue
  if ($info) {{ Log "Updated exe: $($info.FullName) LastWriteTime=$($info.LastWriteTime) FileVersion=$($info.VersionInfo.FileVersion)" }}
  Start-Sleep -Milliseconds 300
  $relaunched = Start-Process -FilePath $TargetExe -WorkingDirectory $TargetDir -PassThru
  Log "Relaunched $TargetExe (PID=$($relaunched.Id))"
  Remove-Item -LiteralPath $ExtDir -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $WorkDir -Recurse -Force -ErrorAction SilentlyContinue
  Log "Cleaned up extracted folder and archive"
}} catch {{
  Log "ERROR: $($_.Exception.Message)"
  if (Test-Path -LiteralPath $TargetExe) {{ Start-Process -FilePath $TargetExe -WorkingDirectory $TargetDir }}
}}
"#
            )
        }
    };

    fs::write(&helper_script, script_body)
        .map_err(|e| format!("Failed to write update helper script: {e}"))?;

    emit(app, "restarting", 100, "Restarting DarkVoid…");
    let (helper_pid, spawn_mode) = spawn_detached_apply_script(&helper_script)?;
    logs.push(format!(
        "Spawned helper powershell.exe PID={helper_pid} (mode={spawn_mode})"
    ));
    write_update_log(logs_dir, &logs);
    std::thread::sleep(std::time::Duration::from_millis(500));
    app.exit(0);
    Ok(())
}
