# Third-Party Notices

DarkVoid is licensed under the **GNU General Public License v3.0 or later (GPL-3.0-or-later)** (see [LICENSE](LICENSE)) for full compatibility with adapted open-source components.

## Upstream Open-Source Projects Referenced / Adapted
- **VODKA** — Licensed under GNU General Public License v3.0 (`GPL-3.0-or-later`).
  Core runtime crates vendored under `vendor/` and locale/theme structures adapted with DarkVoid branding.
- **Kelvaroq** — Licensed under GNU General Public License v3.0 (`GPL-3.0-or-later`).
  Concepts and helper patterns adapted for the watchdog (`darkvoid-watch`), NVIDIA profile helper (`darkvoid-nvprofile`), library folder discovery, and DXCache hygiene.

## Open-Source Libraries & Tools
- **Rust / Cargo Ecosystem:** `tauri`, `tauri-plugin-dialog`, `tauri-plugin-single-instance`, `serde`, `serde_json`, `windows-sys`, `mimalloc`, `blake3`, `clap`, `anyhow`, and transitive crates listed in `Cargo.lock`.
- **Node / Frontend Ecosystem:** `@tauri-apps/api`, `@tauri-apps/plugin-dialog`, `@tauri-apps/cli`, `typescript`, `vite` (see `apps/darkvoid-launcher/package.json` and `pnpm-lock.yaml`).
- **Fonts:**
  - **Space Grotesk** — SIL Open Font License 1.1 (OFL-1.1)
  - **Inter** — SIL Open Font License 1.1 (OFL-1.1)
- **Opus Audio Codec:** `third-party/opus-1.5.2` — BSD 3-Clause License (Xiph.Org Foundation).

## Proprietary Runtime SDKs (Not Bundled)
DarkVoid does **not** include or redistribute proprietary third-party SDK binaries (`D3D12Core.dll`, `nvngx_*.dll`, `sl.*.dll`, `amd_fidelityfx_*.dll`, `libxess*.dll`, `libxell.dll`, `MFGUnlocker.dll`, `SDL3.dll`). Users obtain them separately and verify SHA-256 checksums locally using `scripts/get-runtimes.ps1`.
