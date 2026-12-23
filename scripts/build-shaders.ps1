#Requires -Version 5.1
<#
.SYNOPSIS
Compiles DarkVoid's master replacement shaders (VODKA 0.9.0 baseline) to DXIL and generates
shaders/shader-manifest.json with SHA-256 digests, Kelvaroq cut/ toggles, and retired-shader guards.
#>
[CmdletBinding()]
param(
    [string]$Root = '',
    [string]$DxcPath = $env:DXC
)

$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($Root)) {
    $Root = Split-Path -Parent $PSScriptRoot
}

if ([string]::IsNullOrWhiteSpace($DxcPath)) {
    $fallback = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe'
    if (Test-Path $fallback) {
        $DxcPath = $fallback
    } else {
        $cmd = Get-Command dxc -ErrorAction SilentlyContinue
        if ($cmd) { $DxcPath = $cmd.Source }
    }
}

if (-not (Test-Path $DxcPath)) {
    throw "dxc.exe not found. Set `$env:DXC or install Windows SDK 10.0.26100.0."
}

$replaceDir = Join-Path $Root 'shaders\replace'
$cutDir     = Join-Path $Root 'shaders\cut'
$outDir     = Join-Path $Root 'shaders\dxil'
$odDir      = Join-Path $outDir 'nvidia-od'
$manifest   = Join-Path $Root 'shaders\shader-manifest.json'

New-Item -ItemType Directory -Force -Path $outDir, $odDir | Out-Null

$stageProfiles = @{
    compute = 'cs_6_6'
    pixel   = 'ps_6_6'
    vertex  = 'vs_6_6'
    mesh    = 'ms_6_6'
}

# Retired shaders mirrored from upstream/vodka-src/crates/larp-gpu/src/retired_shaders.rs
$retiredShaders = @(
    'adc5c689b0552cc2.mesh',
    '89a622617919c92a.mesh',
    'a6a6702e5c2a8ba9.mesh',
    'b7a81f5b96f4ca93.mesh',
    '64ea0f3428db6a24.pixel',
    '6539386abadf88c7.pixel',
    '43e24028d4a1faef.pixel',
    '43fc2af1f70920f1.pixel',
    '456f02b52910aabc.pixel',
    '2d0cace65bc05bb2.pixel',
    'e732a8b4bea4c0dd.vertex',
    '1d7b30217b395cd8.vertex',
    '23f70fe3863757dc.vertex',
    '25ebc92075b62822.vertex',
    '72c739b61097456d.vertex',
    'f841ad74ec6e7367.mesh',
    '5bd95fdec765c0d6.mesh',
    '6697dff15287e544.compute'
)

$sidecarExts = @('.views', '.interface', '.cbvs', '.srvs', '.tsrvs', '.tuavs')

Write-Host "Using DXC: $DxcPath"
$compiled = 0
$skippedRetired = 0
$warnings = 0
$failed = [System.Collections.Generic.List[string]]::new()
$warningList = [System.Collections.Generic.List[string]]::new()
$dxilEntries = [ordered]@{}

# Remove any previously compiled retired DXILs so shaders/dxil stays spotless.
foreach ($r in $retiredShaders) {
    $stalePath = Join-Path $outDir "$r.dxil"
    if (Test-Path $stalePath) {
        Remove-Item -Path $stalePath -Force
    }
}

$files = Get-ChildItem -File $replaceDir | Sort-Object Name
foreach ($f in $files) {
    $ext = $f.Extension.ToLowerInvariant()
    if ($sidecarExts -contains $ext) {
        $stemSide = [System.IO.Path]::GetFileNameWithoutExtension($f.Name)
        if ($retiredShaders -contains $stemSide) { continue }
        Copy-Item -Path $f.FullName -Destination (Join-Path $outDir $f.Name) -Force
        continue
    }
    if ($ext -ne '.hlsl') { continue }

    $stem = [System.IO.Path]::GetFileNameWithoutExtension($f.Name)
    if ($retiredShaders -contains $stem) {
        $skippedRetired++
        continue
    }
    $parts = $stem.Split('.')
    if ($parts.Length -ne 2 -or -not ($parts[0] -match '^[0-9a-f]{16}$') -or -not $stageProfiles.ContainsKey($parts[1])) {
        $failed.Add("$($f.Name): invalid naming convention")
        continue
    }

    $profile = $stageProfiles[$parts[1]]
    $dst = Join-Path $outDir "$stem.dxil"
    $psi = [System.Diagnostics.ProcessStartInfo]::new()
    $psi.FileName = $DxcPath
    $psi.Arguments = "-nologo -T $profile -E main -HV 2021 -O3 -Qstrip_reflect `"$($f.FullName)`" -Fo `"$dst`""
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $proc = [System.Diagnostics.Process]::Start($psi)
    $stderr = $proc.StandardError.ReadToEnd()
    $proc.WaitForExit()

    if ($proc.ExitCode -ne 0) {
        $failed.Add("$($f.Name) (exit $($proc.ExitCode)): $($stderr.Trim())")
        continue
    }
    if (-not [string]::IsNullOrWhiteSpace($stderr)) {
        $warnings++
        $warningList.Add("$($f.Name): $($stderr.Trim())")
    }
    $compiled++
    $hash = (Get-FileHash -Path $dst -Algorithm SHA256).Hash.ToLowerInvariant()
    $dxilEntries["$stem.dxil"] = [ordered]@{
        sha256  = $hash
        bytes   = (Get-Item $dst).Length
        profile = $profile
        opt     = '-O3'
        retired = ($retiredShaders -contains $stem)
    }

    if ($stem -eq '191ecaed66eea3b1.compute') {
        $odDst = Join-Path $odDir "$stem.dxil"
        $psiOd = [System.Diagnostics.ProcessStartInfo]::new()
        $psiOd.FileName = $DxcPath
        $psiOd.Arguments = "-nologo -T $profile -E main -HV 2021 -Od -Qstrip_reflect `"$($f.FullName)`" -Fo `"$odDst`""
        $psiOd.RedirectStandardOutput = $true
        $psiOd.RedirectStandardError = $true
        $psiOd.UseShellExecute = $false
        $psiOd.CreateNoWindow = $true
        $procOd = [System.Diagnostics.Process]::Start($psiOd)
        $errOd = $procOd.StandardError.ReadToEnd()
        $procOd.WaitForExit()
        if ($procOd.ExitCode -ne 0) {
            $failed.Add("nvidia-od/$($f.Name) (exit $($procOd.ExitCode)): $($errOd.Trim())")
        } else {
            $compiled++
            $odHash = (Get-FileHash -Path $odDst -Algorithm SHA256).Hash.ToLowerInvariant()
            $dxilEntries["nvidia-od/$stem.dxil"] = [ordered]@{
                sha256  = $odHash
                bytes   = (Get-Item $odDst).Length
                profile = $profile
                opt     = '-Od'
                retired = $false
            }
        }
    }
}

$cutEntries = [ordered]@{}
if (Test-Path $cutDir) {
    foreach ($sub in (Get-ChildItem -Directory $cutDir | Sort-Object Name)) {
        $items = [ordered]@{}
        foreach ($cf in (Get-ChildItem -File -Filter '*.dxil' $sub.FullName | Sort-Object Name)) {
            $items[$cf.Name] = [ordered]@{
                sha256 = (Get-FileHash -Path $cf.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
                bytes  = $cf.Length
            }
        }
        $cutEntries[$sub.Name] = $items
    }
}

$manifestObj = [ordered]@{
    schema_version  = 1
    dxc_path        = $DxcPath
    compiled_count  = $compiled
    warning_count   = $warnings
    failed_count    = $failed.Count
    retired_shaders = $retiredShaders
    dxil            = $dxilEntries
    cut_toggles     = $cutEntries
}

$manifestObj | ConvertTo-Json -Depth 6 | Set-Content -Path $manifest -Encoding UTF8

Write-Host "Shader build complete: compiled=$compiled, skipped_retired=$skippedRetired, warnings=$warnings, failed=$($failed.Count)"
if ($warningList.Count -gt 0) {
    Write-Host "=== WARNINGS ==="
    $warningList | Select-Object -First 15 | ForEach-Object { Write-Host "  $_" }
}
if ($failed.Count -gt 0) {
    Write-Host "=== FAILURES ==="
    $failed | ForEach-Object { Write-Host "  $_" }
    exit 1
}
