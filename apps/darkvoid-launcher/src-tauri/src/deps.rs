use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

struct ManifestItem {
    id: &'static str,
    name: &'static str,
    group: &'static str,
    rel: &'static str,
    alt: &'static [&'static str],
    version: &'static str,
    sha256: &'static str,
    optional: bool,
}

const MANIFEST: &[ManifestItem] = &[
    ManifestItem { id: "d3d12-core", name: "D3D12 Agility SDK", group: "D3D12", rel: r"D3D12\D3D12Core.dll", alt: &[r"native\D3D12\D3D12Core.dll"], version: "1.620.2.0", sha256: "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0", optional: false },
    ManifestItem { id: "dlss-sr", name: "NVIDIA DLSS Super Resolution", group: "DLSS", rel: r"dlss\nvngx_dlss.dll", alt: &[r"streamline\nvngx_dlss.dll", r"native\streamline\nvngx_dlss.dll"], version: "310.9.16.0", sha256: "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e", optional: false },
    ManifestItem { id: "dlss-rr", name: "NVIDIA DLSS Ray Reconstruction", group: "DLSS", rel: r"dlss\nvngx_dlssd.dll", alt: &[r"streamline\nvngx_dlssd.dll", r"native\streamline\nvngx_dlssd.dll"], version: "310.9.16.0", sha256: "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee", optional: false },
    ManifestItem { id: "dlss-fg", name: "NVIDIA DLSS Frame Generation", group: "Streamline", rel: r"streamline\nvngx_dlssg.dll", alt: &[r"native\streamline\nvngx_dlssg.dll"], version: "310.9.16.0", sha256: "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7", optional: false },
    ManifestItem { id: "reflex-latewarp", name: "NVIDIA Reflex 2 Frame Warp", group: "Latewarp", rel: r"streamline\nvngx_latewarp.dll", alt: &[r"dlss\nvngx_latewarp.dll", r"native\streamline\nvngx_latewarp.dll"], version: "310.7.0.0", sha256: "4cd075c1602458f731480db39c8c84965fb15c36e77c5ecc3304a6c199a893d2", optional: true },
    ManifestItem { id: "sl-common", name: "Streamline Common", group: "Streamline", rel: r"streamline\sl.common.dll", alt: &[r"native\streamline\sl.common.dll"], version: "2.14.16.0", sha256: "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75", optional: false },
    ManifestItem { id: "sl-dlss-g", name: "Streamline DLSS-G", group: "Streamline", rel: r"streamline\sl.dlss_g.dll", alt: &[r"native\streamline\sl.dlss_g.dll"], version: "2.14.16.0", sha256: "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f", optional: false },
    ManifestItem { id: "sl-interposer", name: "Streamline Interposer", group: "Streamline", rel: r"streamline\sl.interposer.dll", alt: &[r"native\streamline\sl.interposer.dll"], version: "2.14.16.0", sha256: "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf", optional: false },
    ManifestItem { id: "sl-pcl", name: "Streamline PCL", group: "Streamline", rel: r"streamline\sl.pcl.dll", alt: &[r"native\streamline\sl.pcl.dll"], version: "2.14.16.0", sha256: "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770", optional: false },
    ManifestItem { id: "sl-reflex", name: "Streamline Reflex", group: "Streamline", rel: r"streamline\sl.reflex.dll", alt: &[r"native\streamline\sl.reflex.dll"], version: "2.14.16.0", sha256: "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122", optional: false },
    ManifestItem { id: "mfg-unlocker", name: "MFG Unlocker", group: "MFG", rel: r"mfg\MFGUnlocker.dll", alt: &[r"native\mfg-unlocker\MFGUnlocker.dll"], version: "1.7.3.5", sha256: "ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c", optional: true },
    ManifestItem { id: "fsr-loader", name: "AMD FidelityFX Loader", group: "FSR", rel: r"fsr\amd_fidelityfx_loader_dx12.dll", alt: &[r"native\fsr\amd_fidelityfx_loader_dx12.dll"], version: "2.3.0.2740", sha256: "e2d85aa05a9bd9ed8b38935fdf5199372cca6f74c12015143bb6f945ee1608aa", optional: false },
    ManifestItem { id: "fsr-upscaler", name: "AMD FSR Upscaler", group: "FSR", rel: r"fsr\amd_fidelityfx_upscaler_dx12.dll", alt: &[r"native\fsr\amd_fidelityfx_upscaler_dx12.dll"], version: "4.1.1.2740", sha256: "d0dcccc74a43c44ba435b7a369b456e0970d8a4464e4bd683119b374f2c9fb46", optional: false },
    ManifestItem { id: "fsr-fg", name: "AMD FSR Frame Generation", group: "FSR", rel: r"fsr\amd_fidelityfx_framegeneration_dx12.dll", alt: &[r"native\fsr\amd_fidelityfx_framegeneration_dx12.dll"], version: "4.0.1.2740", sha256: "02297beedd285e822d3a64f314cf00faf378dcec0edc47ff0c4dd71b3a8c2f18", optional: false },
    ManifestItem { id: "fsr-denoiser", name: "AMD FSR Ray Regeneration", group: "FSR-RR", rel: r"fsr\amd_fidelityfx_denoiser_dx12.dll", alt: &[r"native\fsr\amd_fidelityfx_denoiser_dx12.dll"], version: "1.2.0.2740", sha256: "48f1e5888ba6a0a3d59a98b9751e37c392b0f7b8c223d0082d5c1f40642879d3", optional: true },
    ManifestItem { id: "xess-core", name: "Intel XeSS", group: "XeSS", rel: r"xess\libxess.dll", alt: &[r"native\xess\libxess.dll"], version: "2.0.2.68", sha256: "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7", optional: false },
    ManifestItem { id: "xess-fg", name: "Intel XeSS Frame Generation", group: "XeSS", rel: r"xess\libxess_fg.dll", alt: &[r"native\xess\libxess_fg.dll"], version: "1.3.1.78", sha256: "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27", optional: false },
    ManifestItem { id: "xess-xell", name: "Intel XeLL Low Latency", group: "XeSS", rel: r"xess\libxell.dll", alt: &[r"native\xess\libxell.dll"], version: "1.3.2.10", sha256: "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7", optional: false },
    ManifestItem { id: "sdl3", name: "SDL3 Runtime", group: "SDL3", rel: r"SDL3.dll", alt: &[r"native\SDL3.dll"], version: "3.4.22.0", sha256: "6cffcf8abea2d0368ac7685e1e9bdf02a4f8d02bc33f623801f5898de70c9aa1", optional: false },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyRow {
    pub id: String,
    pub name: String,
    pub group: String,
    pub relative_path: String,
    pub expected_version: String,
    pub expected_sha256: String,
    pub actual_sha256: Option<String>,
    pub status: String,
    pub optional: bool,
    pub local_fallback_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrereqRow {
    pub name: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyReport {
    pub ok: usize,
    pub missing: usize,
    pub mismatch: usize,
    pub total: usize,
    pub rows: Vec<DependencyRow>,
    pub prereqs: Vec<PrereqRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DepProgressEvent {
    pub id: String,
    pub relative_path: String,
    pub stage: String,
    pub message: String,
    pub done: usize,
    pub total: usize,
}

// Pure-Rust FIPS 180-4 SHA-256 (zero external dependencies)
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }
    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

pub(crate) fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut buf = [0u8; 65536];
    let mut tail = Vec::with_capacity(128);
    let mut total_len: u64 = 0;

    loop {
        let n = file.read(&mut buf).map_err(|e| format!("read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        total_len += n as u64;
        tail.extend_from_slice(&buf[..n]);
        while tail.len() >= 64 {
            let block: [u8; 64] = tail[..64].try_into().unwrap();
            sha256_compress(&mut state, &block);
            tail.drain(..64);
        }
    }

    tail.push(0x80);
    while (tail.len() % 64) != 56 {
        tail.push(0);
    }
    tail.extend_from_slice(&(total_len * 8).to_be_bytes());
    for chunk in tail.chunks_exact(64) {
        let block: [u8; 64] = chunk.try_into().unwrap();
        sha256_compress(&mut state, &block);
    }

    let mut hex = String::with_capacity(64);
    for word in state {
        hex.push_str(&format!("{word:08x}"));
    }
    Ok(hex)
}

fn find_in_dir(base: &Path, item: &ManifestItem) -> Option<PathBuf> {
    let primary = base.join(item.rel);
    if primary.is_file() {
        return Some(primary);
    }
    for alt in item.alt {
        let p = base.join(alt);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn find_verified_fallback(item: &ManifestItem, fallback_dirs: &[PathBuf]) -> Option<PathBuf> {
    for root_path in fallback_dirs {
        if !root_path.is_dir() {
            continue;
        }
        if let Some(candidate) = find_in_dir(root_path, item)
            && let Ok(hash) = sha256_file(&candidate)
            && hash == item.sha256
        {
            return Some(candidate);
        }
    }
    None
}

fn check_prereqs(driver_version: &str) -> Vec<PrereqRow> {
    let vc_ok = Path::new(r"C:\Windows\System32\vcruntime140.dll").is_file()
        && Path::new(r"C:\Windows\System32\msvcp140.dll").is_file();
    let wv2_ok = Path::new(r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application").is_dir()
        || Path::new(r"C:\Program Files\Microsoft\EdgeWebView\Application").is_dir();
    let nv_ok = !driver_version.is_empty() && driver_version != "unknown";

    vec![
        PrereqRow {
            name: "VC++ 2015–2022 Redistributable (x64)".into(),
            status: if vc_ok { "ok".into() } else { "missing".into() },
            detail: if vc_ok { "System32 runtime present".into() } else { "vcruntime140.dll not found".into() },
        },
        PrereqRow {
            name: "Microsoft WebView2 Runtime".into(),
            status: if wv2_ok { "ok".into() } else { "missing".into() },
            detail: if wv2_ok { "Installed".into() } else { "Not detected".into() },
        },
        PrereqRow {
            name: "NVIDIA Driver".into(),
            status: if nv_ok { "ok".into() } else { "missing".into() },
            detail: if nv_ok { format!("Driver {driver_version}") } else { "nvidia-smi unavailable".into() },
        },
    ]
}

pub fn check_dependencies(
    dist_dir: &Path,
    driver_version: &str,
    fallback_dirs: &[PathBuf],
) -> DependencyReport {
    let mut rows = Vec::with_capacity(MANIFEST.len());
    let mut ok = 0usize;
    let mut missing = 0usize;
    let mut mismatch = 0usize;

    for item in MANIFEST {
        let found = find_in_dir(dist_dir, item);
        let (status, actual_sha256) = match found {
            None => {
                missing += 1;
                ("missing".to_string(), None)
            }
            Some(path) => match sha256_file(&path) {
                Ok(hash) if hash == item.sha256 => {
                    ok += 1;
                    ("ok".to_string(), Some(hash))
                }
                Ok(hash) => {
                    mismatch += 1;
                    ("mismatch".to_string(), Some(hash))
                }
                Err(_) => {
                    mismatch += 1;
                    ("mismatch".to_string(), None)
                }
            },
        };
        let local_fallback_available =
            status != "ok" && find_verified_fallback(item, fallback_dirs).is_some();

        rows.push(DependencyRow {
            id: item.id.to_string(),
            name: item.name.to_string(),
            group: item.group.to_string(),
            relative_path: item.rel.to_string(),
            expected_version: item.version.to_string(),
            expected_sha256: item.sha256.to_string(),
            actual_sha256,
            status,
            optional: item.optional,
            local_fallback_available,
        });
    }

    DependencyReport {
        ok,
        missing,
        mismatch,
        total: MANIFEST.len(),
        rows,
        prereqs: check_prereqs(driver_version),
    }
}

fn download_online_asset(
    app: &AppHandle,
    item: &ManifestItem,
    url: &str,
    dest: &Path,
    idx: usize,
    total: usize,
) -> Result<String, String> {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;

    let work = std::env::temp_dir().join("DarkVoidDeps");
    let _ = fs::create_dir_all(&work);
    let cache_name = url
        .rsplit('/')
        .next()
        .unwrap_or(item.id)
        .replace(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-' && c != '_', "_");
    let dl_path = work.join(&cache_name);
    let url_esc = url.replace('\'', "''");
    let dl_esc = dl_path.display().to_string().replace('\'', "''");
    let ext_dir = work.join(format!("{cache_name}-ext"));
    let ext_esc = ext_dir.display().to_string().replace('\'', "''");
    let target_name = Path::new(item.rel)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .replace('\'', "''");
    let is_archive = url.ends_with(".zip") || url.ends_with(".nupkg") || url.contains("nuget.org/");

    let ps = format!(
        r#"
$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath '{dl_esc}') -or (Get-Item -LiteralPath '{dl_esc}').Length -eq 0) {{
  Add-Type -AssemblyName System.Net.Http
  $client = [System.Net.Http.HttpClient]::new()
  $client.DefaultRequestHeaders.UserAgent.ParseAdd('DarkVoid-Launcher')
  $resp = $client.GetAsync('{url_esc}', [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
  $resp.EnsureSuccessStatusCode() | Out-Null
  $len = $resp.Content.Headers.ContentLength
  $stream = $resp.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
  $out = [System.IO.File]::Create('{dl_esc}')
  $buf = New-Object byte[] 65536
  $read = 0L
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  $lastMs = -200L
  while (($n = $stream.Read($buf, 0, $buf.Length)) -gt 0) {{
    $out.Write($buf, 0, $n)
    $read += $n
    if ($len -gt 0 -and ($sw.ElapsedMilliseconds - $lastMs) -ge 150) {{
      Write-Output ("PCT=" + [int][math]::Floor(($read * 100.0) / $len))
      $lastMs = $sw.ElapsedMilliseconds
    }}
  }}
  $out.Close(); $stream.Close(); $client.Dispose()
  Write-Output 'PCT=100'
}} else {{
  Write-Output 'PCT=100'
}}
if ({is_archive_flag}) {{
  if (-not (Test-Path -LiteralPath '{ext_esc}')) {{
    $zipCopy = '{dl_esc}.zip'
    Copy-Item -Force -LiteralPath '{dl_esc}' -Destination $zipCopy
    Expand-Archive -LiteralPath $zipCopy -DestinationPath '{ext_esc}' -Force
    Remove-Item -Force -LiteralPath $zipCopy -ErrorAction SilentlyContinue
  }}
  $match = Get-ChildItem -Path '{ext_esc}' -Filter '{target_name}' -Recurse -File | Where-Object {{ $_.FullName -match 'x64|win64|rel' }} | Select-Object -First 1
  if (-not $match) {{ $match = Get-ChildItem -Path '{ext_esc}' -Filter '{target_name}' -Recurse -File | Select-Object -First 1 }}
  if (-not $match) {{ throw "Could not find {target_name} inside downloaded archive" }}
  Write-Output ("FOUND=" + $match.FullName)
}} else {{
  Write-Output ("FOUND={dl_esc}")
}}
"#,
        is_archive_flag = if is_archive { "$true" } else { "$false" }
    );

    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start downloader for {}: {e}", item.rel))?;

    let mut found_path = None;
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(p) = line.strip_prefix("PCT=") {
                let _ = app.emit(
                    "deps-progress",
                    DepProgressEvent {
                        id: item.id.to_string(),
                        relative_path: item.rel.to_string(),
                        stage: "downloading".into(),
                        message: format!("Downloading {}… {}%", item.rel, p.trim()),
                        done: idx,
                        total,
                    },
                );
            } else if let Some(fp) = line.strip_prefix("FOUND=") {
                found_path = Some(fp.trim().to_string());
            }
        }
    }

    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        let mut err = String::new();
        if let Some(stderr) = child.stderr.take() {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                err.push_str(&line);
                err.push(' ');
            }
        }
        return Err(format!("Download failed for {}: {}", item.rel, err.trim()));
    }

    let src = found_path.ok_or_else(|| format!("Downloader did not locate {} after extract", item.rel))?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension("dll.tmp");
    fs::copy(&src, &tmp).map_err(|e| e.to_string())?;
    let hash = sha256_file(&tmp)?;
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
    Ok(hash)
}

fn official_download_url(id: &str) -> Option<&'static str> {
    match id {
        "d3d12-core" => Some("https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg"),
        "dlss-sr" => Some("https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlss.dll"),
        "dlss-rr" => Some("https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlssd.dll"),
        "dlss-fg" => Some("https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlssg.dll"),
        "sl-common"
        | "sl-dlss-g"
        | "sl-interposer"
        | "sl-pcl"
        | "sl-reflex" => Some("https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip"),
        "fsr-loader"
        | "fsr-upscaler"
        | "fsr-fg"
        | "fsr-denoiser" => Some("https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases/download/v2.3.0/FidelityFX-Samples-v2.3.0-prebuilt.zip"),
        "xess-core"
        | "xess-fg"
        | "xess-xell" => Some("https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip"),
        "sdl3" => Some("https://github.com/libsdl-org/SDL/releases/download/release-3.4.22/SDL3-3.4.22-win32-x64.zip"),
        _ => None,
    }
}

pub fn install_missing_dependencies(
    app: &AppHandle,
    dist_dir: &Path,
    driver_version: &str,
    fallback_dirs: &[PathBuf],
    ids: Vec<String>,
) -> Result<DependencyReport, String> {
    let targets: Vec<&ManifestItem> = if ids.is_empty() {
        MANIFEST
            .iter()
            .filter(|item| {
                match find_in_dir(dist_dir, item) {
                    None => true,
                    Some(p) => sha256_file(&p).ok().as_deref() != Some(item.sha256),
                }
            })
            .collect()
    } else {
        MANIFEST
            .iter()
            .filter(|item| ids.iter().any(|id| id == item.id))
            .collect()
    };

    let mut installed = 0usize;
    let mut skipped = 0usize;
    let mut failed = 0usize;
    let mut log_lines = Vec::new();
    let total = targets.len();
    for (idx, item) in targets.iter().enumerate() {
        let _ = app.emit(
            "deps-progress",
            DepProgressEvent {
                id: item.id.to_string(),
                relative_path: item.rel.to_string(),
                stage: "verifying".into(),
                message: format!("Installing {} ({}/{})…", item.rel, idx + 1, total),
                done: idx,
                total,
            },
        );

        let dst = dist_dir.join(item.rel);
        let outcome: Result<(), String> = if let Some(src) = find_verified_fallback(item, fallback_dirs) {
            (|| {
                if let Some(parent) = dst.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("create dir {}: {e}", parent.display()))?;
                }
                let tmp = dst.with_extension("dll.tmp");
                fs::copy(&src, &tmp)
                    .map_err(|e| format!("stage {} -> {}: {e}", src.display(), tmp.display()))?;
                let staged_hash = sha256_file(&tmp)?;
                if staged_hash != item.sha256 {
                    let _ = fs::remove_file(&tmp);
                    return Err(format!(
                        "SHA-256 mismatch for {}: expected {}, got {}",
                        item.rel, item.sha256, staged_hash
                    ));
                }
                if dst.exists() {
                    let _ = fs::remove_file(&dst);
                }
                fs::rename(&tmp, &dst)
                    .map_err(|e| format!("commit {}: {e}", dst.display()))?;
                Ok(())
            })()
        } else if let Some(url) = official_download_url(item.id) {
            download_online_asset(app, item, url, &dst, idx, total).map(|_| ())
        } else {
            skipped += 1;
            let msg = format!(
                "No direct public URL for {} ({}) — configure Verified SDK Fallback Dirs if needed.",
                item.rel, item.version
            );
            log_lines.push(format!("[SKIP] {msg}"));
            let _ = app.emit(
                "deps-progress",
                DepProgressEvent {
                    id: item.id.to_string(),
                    relative_path: item.rel.to_string(),
                    stage: "skipped".into(),
                    message: msg,
                    done: idx + 1,
                    total,
                },
            );
            continue;
        };

        match outcome {
            Ok(()) => {
                installed += 1;
                log_lines.push(format!("[OK] Installed {}", item.rel));
                let _ = app.emit(
                    "deps-progress",
                    DepProgressEvent {
                        id: item.id.to_string(),
                        relative_path: item.rel.to_string(),
                        stage: "installed".into(),
                        message: format!("Installed {}", item.rel),
                        done: idx + 1,
                        total,
                    },
                );
            }
            Err(err) => {
                failed += 1;
                log_lines.push(format!("[FAIL] {err}"));
                let _ = app.emit(
                    "deps-progress",
                    DepProgressEvent {
                        id: item.id.to_string(),
                        relative_path: item.rel.to_string(),
                        stage: "failed".into(),
                        message: err,
                        done: idx + 1,
                        total,
                    },
                );
            }
        }
    }

    let summary = format!("Deps summary: installed={installed}, skipped={skipped}, failed={failed}, total={total}");
    log_lines.push(summary.clone());
    let log_dir = dist_dir.join("data").join("logs");
    let _ = fs::create_dir_all(&log_dir);
    let _ = fs::write(log_dir.join("deps.log"), log_lines.join("\n"));

    let _ = app.emit(
        "deps-progress",
        DepProgressEvent {
            id: "summary".into(),
            relative_path: String::new(),
            stage: "done".into(),
            message: summary,
            done: total,
            total,
        },
    );

    Ok(check_dependencies(dist_dir, driver_version, fallback_dirs))
}
