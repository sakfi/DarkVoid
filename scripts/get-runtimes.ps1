#Requires -Version 5.1
<#
.SYNOPSIS
Unified DarkVoid SHA-256 runtime manifest & verifier (ported from VODKA 0.9.0 + Kelvaroq test.46).

.PARAMETER Destination
Target runtime directory to download into or verify.

.PARAMETER VerifyOnly
Verify SHA-256 digests against existing files in -Destination without downloading anything.

.PARAMETER IncludeDlssInt8
Include the optional SM86/SM75 INT8-quantized DLSS acceleration pack (RTX 20/30).
#>
[CmdletBinding()]
param(
    [string]$Destination = '',
    [switch]$VerifyOnly,
    [switch]$IncludeDlssInt8
)

$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($Destination)) {
    $Destination = Join-Path (Split-Path -Parent $PSScriptRoot) 'runtimes'
}

# Pinned SHA-256 manifest derived from verified local Golden References.
$manifest = @(
    @{ Group='D3D12';       Rel='D3D12\D3D12Core.dll';                       Ver='1.620.2.0';  Sha256='70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0'; Url='https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg'; Alt=@('native\D3D12\D3D12Core.dll'); Optional=$false }
    @{ Group='DLSS';        Rel='dlss\nvngx_dlss.dll';                       Ver='310.9.16.0'; Sha256='d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e'; Url='https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlss.dll'; Alt=@('streamline\nvngx_dlss.dll','native\streamline\nvngx_dlss.dll'); Optional=$false }
    @{ Group='DLSS';        Rel='dlss\nvngx_dlssd.dll';                      Ver='310.9.16.0'; Sha256='b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee'; Url='https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlssd.dll'; Alt=@('streamline\nvngx_dlssd.dll','native\streamline\nvngx_dlssd.dll'); Optional=$false }
    @{ Group='Streamline';  Rel='streamline\nvngx_dlssg.dll';                Ver='310.9.16.0'; Sha256='8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7'; Url='https://raw.githubusercontent.com/NVIDIA/DLSS/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlssg.dll'; Alt=@('native\streamline\nvngx_dlssg.dll'); Optional=$false }
    @{ Group='Latewarp';    Rel='streamline\nvngx_latewarp.dll';             Ver='Reflex2';    Sha256='4cd075c1602458f731480db39c8c84965fb15c36e77c5ecc3304a6c199a893d2'; Url='https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'; Alt=@('native\streamline\nvngx_latewarp.dll'); Optional=$true }
    @{ Group='Streamline';  Rel='streamline\sl.common.dll';                  Ver='2.14.16.0';  Sha256='38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75'; Url='https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'; Alt=@('native\streamline\sl.common.dll'); Optional=$false }
    @{ Group='Streamline';  Rel='streamline\sl.dlss_g.dll';                  Ver='2.14.16.0';  Sha256='3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f'; Url='https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'; Alt=@('native\streamline\sl.dlss_g.dll'); Optional=$false }
    @{ Group='Streamline';  Rel='streamline\sl.interposer.dll';              Ver='2.14.16.0';  Sha256='b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf'; Url='https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'; Alt=@('native\streamline\sl.interposer.dll'); Optional=$false }
    @{ Group='Streamline';  Rel='streamline\sl.pcl.dll';                     Ver='2.14.16.0';  Sha256='5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770'; Url='https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'; Alt=@('native\streamline\sl.pcl.dll'); Optional=$false }
    @{ Group='Streamline';  Rel='streamline\sl.reflex.dll';                  Ver='2.14.16.0';  Sha256='443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122'; Url='https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip'; Alt=@('native\streamline\sl.reflex.dll'); Optional=$false }
    @{ Group='MFG';         Rel='mfg\MFGUnlocker.dll';                       Ver='1.7.3.5';    Sha256='ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c'; Url=''; Alt=@('native\mfg-unlocker\MFGUnlocker.dll'); Optional=$true }
    @{ Group='FSR';         Rel='fsr\amd_fidelityfx_loader_dx12.dll';        Ver='2.3.0.2740'; Sha256='e2d85aa05a9bd9ed8b38935fdf5199372cca6f74c12015143bb6f945ee1608aa'; Url='https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases/download/v2.3.0/FidelityFX-Samples-v2.3.0-prebuilt.zip'; Alt=@('native\fsr\amd_fidelityfx_loader_dx12.dll'); Optional=$false }
    @{ Group='FSR';         Rel='fsr\amd_fidelityfx_upscaler_dx12.dll';      Ver='4.1.1.2740'; Sha256='d0dcccc74a43c44ba435b7a369b456e0970d8a4464e4bd683119b374f2c9fb46'; Url='https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases/download/v2.3.0/FidelityFX-Samples-v2.3.0-prebuilt.zip'; Alt=@('native\fsr\amd_fidelityfx_upscaler_dx12.dll'); Optional=$false }
    @{ Group='FSR';         Rel='fsr\amd_fidelityfx_framegeneration_dx12.dll'; Ver='4.0.1.2740'; Sha256='02297beedd285e822d3a64f314cf00faf378dcec0edc47ff0c4dd71b3a8c2f18'; Url='https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases/download/v2.3.0/FidelityFX-Samples-v2.3.0-prebuilt.zip'; Alt=@('native\fsr\amd_fidelityfx_framegeneration_dx12.dll'); Optional=$false }
    @{ Group='FSR-RR';      Rel='fsr\amd_fidelityfx_denoiser_dx12.dll';      Ver='1.2.0.2740'; Sha256='48f1e5888ba6a0a3d59a98b9751e37c392b0f7b8c223d0082d5c1f40642879d3'; Url='https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/releases/download/v2.3.0/FidelityFX-Samples-v2.3.0-prebuilt.zip'; Alt=@('native\fsr\amd_fidelityfx_denoiser_dx12.dll'); Optional=$true }
    @{ Group='XeSS';        Rel='xess\libxess.dll';                          Ver='2.0.2.68';   Sha256='251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7'; Url='https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip'; Alt=@('native\xess\libxess.dll'); Optional=$false }
    @{ Group='XeSS';        Rel='xess\libxess_fg.dll';                       Ver='1.3.1.78';   Sha256='ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27'; Url='https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip'; Alt=@('native\xess\libxess_fg.dll'); Optional=$false }
    @{ Group='XeSS';        Rel='xess\libxell.dll';                          Ver='1.3.2.10';   Sha256='d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7'; Url='https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip'; Alt=@('native\xess\libxell.dll'); Optional=$false }
    @{ Group='SDL3';        Rel='SDL3.dll';                                  Ver='3.4.22.0';   Sha256='6cffcf8abea2d0368ac7685e1e9bdf02a4f8d02bc33f623801f5898de70c9aa1'; Url='https://github.com/libsdl-org/SDL/releases/download/release-3.4.22/SDL3-3.4.22-win32-x64.zip'; Alt=@('native\SDL3.dll'); Optional=$false }
)

if ($IncludeDlssInt8) {
    $manifest += @{ Group='DLSS-INT8'; Rel='dlss-int8\dlssg_sm86.dll'; Ver='SM86/SM75'; Sha256='898190fe1521027cd6b3a2a881a2558a993be7dbf9c94ec90c6128e36f634a56'; Alt=@(); Optional=$true }
}

if (-not $VerifyOnly) {
    Write-Host "Download mode stubbed until DarkVoid release CDN mirrors are configured."
    Write-Host "Use -VerifyOnly -Destination '<path>' to verify an existing runtime folder against pinned SHA-256 digests."
    Write-Host "Standardized targets: SDL3 3.4.22.0, VIrage 0.7.3.post1, D3D12 1.620.2, DLSS 310.9.16.0, Streamline 2.14.16.0, FSR 4.1.2, XeSS 3.0.2."
    exit 0
}

Write-Host "Verifying runtime directory: $Destination"
$okCount = 0
$missCount = 0
$mismatchCount = 0

foreach ($entry in $manifest) {
    $candidates = @($entry.Rel) + $entry.Alt
    $foundPath = $null
    foreach ($rel in $candidates) {
        $p = Join-Path $Destination $rel
        if (Test-Path -LiteralPath $p) {
            $foundPath = $p
            break
        }
    }
    if (-not $foundPath) {
        $tag = if ($entry.Optional) { 'MISSING (optional)' } else { 'MISSING' }
        Write-Host ("  [{0,-18}] {1} ({2})" -f $tag, $entry.Rel, $entry.Ver)
        $missCount++
        continue
    }
    $actual = (Get-FileHash -LiteralPath $foundPath -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -eq $entry.Sha256) {
        Write-Host ("  [OK                ] {0} ({1})" -f $entry.Rel, $entry.Ver)
        $okCount++
    } else {
        Write-Host ("  [MISMATCH          ] {0} ({1}) actual={2} expected={3}" -f $entry.Rel, $entry.Ver, $actual, $entry.Sha256)
        $mismatchCount++
    }
}

Write-Host ("Summary: ok={0}, missing={1}, mismatch={2}, total={3}" -f $okCount, $missCount, $mismatchCount, $manifest.Count)
if ($mismatchCount -gt 0) {
    exit 2
}
exit 0
