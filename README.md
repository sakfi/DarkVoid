<p align="center">
  <img src="assets/icon.png" width="96" height="96" alt="DarkVoid Eclipse Vortex Icon" />
</p>

<h1 align="center">DARKVOID</h1>

<p align="center">
  <strong>Independent, unofficial open-source Windows launcher &amp; compatibility runtime toolkit.</strong>
</p>

> **Unofficial / Non-Affiliation Notice:** DarkVoid is **not** affiliated with, endorsed by, or sponsored by Rockstar Games, Take-Two Interactive, Microsoft, Xbox, NVIDIA, AMD, or Intel. It contains **no** game files, keys, cracks, or proprietary SDK binaries. You must supply your own legally owned game files. See [DISCLAIMER.md](DISCLAIMER.md) for full details.

---

## Key Features

- **Clean Library & Folder Discovery:** Starts empty with no pre-selected game. Pick or drop your game folder to automatically discover executables, verify companion DLLs, parse local manifest metadata (`MicrosoftGame.Config` / `appxmanifest.xml`), deduplicate entries by Title ID, and cache artwork locally (`data/cache/artwork/`).
- **Pre-Launch Warm-up:** Separate Shader and D3D12 PSO Pipeline pre-caching (`Essential` / `Complete`) verified against build digest and GPU driver.
- **Graphics & Auto-Scaler:** One-click **`Auto-Detect & Optimize for This PC`** (with Undo snapshot), sticky VRAM budget estimator, 12 core upscaling/quality keys, collapsible Experimental Neural Rendering toggle (default off), and DarkVoid's exclusive dynamic per-scene Auto-Scaler.
- **Portable Save Layout & Safe Importer:** Uses the standard `<LARP_DATA_DIR>\7952987A\{saves,storage}` structure with non-destructive importing and automatic backups.
- **Interactive Dependencies & System Tools:** Pure-Rust SHA-256 verification for all 19 runtime SDK DLLs, Windows prerequisite checks, NVIDIA driver profile helper (`darkvoid-nvprofile`), automatic RAM-scaled DXCache rotation, and proxy-free mod loading (`darkvoid-modloader`).
- **Themes & Localization:** DarkVoid Neon Tech default theme plus additional themes and 13 language packs.

## Runtime SDKs Are Not Bundled

Proprietary third-party SDK DLLs (`D3D12Core.dll`, `nvngx_*.dll`, `sl.*.dll`, `amd_fidelityfx_*.dll`, `libxess*.dll`, `libxell.dll`, `MFGUnlocker.dll`, `SDL3.dll`) are **not** stored in this repository or included in release `.zip` packages.

After installing or extracting DarkVoid, verify or stage runtimes locally using SHA-256 verification:

```powershell
.\scripts\get-runtimes.ps1 -VerifyOnly -Destination .\dist
```

## Portable Folder Structure

```text
DarkVoid/
├── DarkVoid.exe
├── darkvoid-engine.exe
├── darkvoid-watch.exe
├── darkvoid-cli.exe
├── darkvoid-nvprofile.exe
└── data/
    ├── save/              # <LARP_DATA_DIR>\7952987A\{saves,storage}
    ├── shaders/
    └── cache/
        ├── pipelines/
        ├── zlib/
        └── artwork/       # Locally extracted at runtime only
```

## Building from Source (Windows)

Requirements: Rust (`1.98.1` MSVC x64), Visual Studio Build Tools 2026 (`VsDevCmd.bat -no_logo -arch=x64`), Windows SDK (`dxc.exe`), Node.js v24+, and `pnpm`.

```powershell
# Compile workspace binaries
cargo build --release -p darkvoid-engine -p darkvoid-watch -p darkvoid-nvprofile -p darkvoid-cli

# Build desktop launcher
cd apps\darkvoid-launcher
pnpm install
pnpm tauri build
```

## Releases

Releases are built manually via **GitHub → Actions → Release → Run workflow** (`workflow_dispatch`), producing:
- `DarkVoid-Setup-v<version>-x64.exe` (NSIS installer)
- `DarkVoid-Portable-v<version>-x64.zip` (portable launcher + companion binaries, no proprietary SDKs)
- `SHA256SUMS.txt`

## License & Governance

- Licensed under the **GNU General Public License v3.0 or later** — see [LICENSE](LICENSE).
- Third-party attributions — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- Disclaimer — [DISCLAIMER.md](DISCLAIMER.md)
- Contributing — [CONTRIBUTING.md](CONTRIBUTING.md)
- Code of Conduct — [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)
- Security Policy — [SECURITY.md](SECURITY.md)
