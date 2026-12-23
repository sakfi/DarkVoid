# Contributing to DarkVoid

Thank you for helping improve DarkVoid!

## Strict Copyright & Safety Policy

Any pull request, issue, or comment that contains, attaches, or links to any of the following will be **closed and rejected immediately**:

- Game binaries, archives, or assets (`*.rpf`, `*.xvd`, `game_scarlett_master*`, Title DLLs, etc.)
- Extracted game artwork, logos, splash banners, or screenshots containing copyrighted material
- Decryption keys, license tokens, cracks, or copy-protection bypasses
- Unverified or proprietary vendor SDK DLLs (`nvngx_*.dll`, `sl.*.dll`, `amd_fidelityfx_*.dll`, `libxess*.dll`, `MFGUnlocker.dll`, `SDL3.dll`)
- Personal save data, crash dumps, or upstream reference folders (`upstream/`)

## Pull Request Checklist

1. Build and test locally on Windows (`VsDevCmd.bat -no_logo -arch=x64`, `pnpm build`, `cargo test --workspace`).
2. Keep DarkVoid's own branding and **Neon Tech** palette intact.
3. Ensure `.gitignore` excludes all local caches, build outputs, and runtime DLLs.
4. Confirm `LICENSE` (GPL-3.0-or-later) compatibility for any new dependencies or adapted code.
5. Update documentation when adding user-facing settings or CLI flags.
