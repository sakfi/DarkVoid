# DarkVoid — Phase 1 Core Merge Plan

> **Workspace:** `D:\Antigravity\DarkVoid`  
> **Read-Only Upstream Sources:**
> - Kelvaroq (`0.3.1-test.46`, commit `233b89f`): `upstream/kelvaroq-src`
> - VODKA (`0.9.0`, commit `e71f45a`): `upstream/vodka-src`  
> **Previous Audit:** `DarkVoid_Feature_Comparison.xlsx`

---

## 1. Verified Toolchain & Alignment

| Component | Status on Machine | Upstream Pin | Notes |
| --- | --- | --- | --- |
| Rust toolchain | `1.98.1-x86_64-pc-windows-msvc` **installed** | `1.98.1` (BOTH repos!) | `stable` (`1.98.0`) is default; use `rust-toolchain.toml` or `cargo +1.98.1` |
| Edition / Resolver | Supported | `edition = "2024"`, `resolver = "3"`, `rust-version = "1.88"` | Identical across both repos |
| MSVC Build Tools | **Visual Studio Build Tools 2026** (`...\Microsoft Visual Studio\18\BuildTools`) | Required | `cl.exe` is not on default PATH; run from VS Developer PowerShell when linking C/C++ deps (`mimalloc`, `tracy`) |
| Windows SDK & `dxc.exe` | **10.0.26100.0** (`C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`) | Required for shader compile | Set `$env:DXC` or add SDK `bin\...\x64` to PATH |
| Python / Node / pnpm | Python `3.14.7`, Node `v24.19.0`, pnpm `11.21.0` | Required for launcher & scripts | All present on PATH |

### Notable Dependency Difference (Conflict Check)
- **External crates are 100% version-aligned** across both `Cargo.toml`s (`anyhow 1.0.104`, `thiserror 2.0.21`, `clap 4.6.9`, `windows 0.62.2`, `windows-sys 0.61.2`, `fast-bcpack =0.2.0`, `iced-x86 1.22.0`, `zlib-rs 0.6.8`, `opus-pure 0.2.4`, `blake3 1.8.7`).
- **One allocator divergence:**
  - `kelvaroq-src/engine/Cargo.toml`: `libmimalloc-sys = "=0.1.49"` (mimalloc 3.3.2, pinned)
  - `vodka-src/Cargo.toml`: `mimalloc = "0.1.52"`
  - **Resolution:** Keep VODKA's `mimalloc = "0.1.52"` when porting `darkvoid-engine` (matches VODKA's PGO profile and build setup).
- **One runtime DLL divergence:**
  - `Kelvaroq`: `SDL3.dll` `3.4.22.0`
  - `VODKA`: `SDL3.dll` `3.4.20.0`
  - **Resolution:** Standardize DarkVoid on **`SDL3.dll` `3.4.22.0`**.

---

## 2. Phase 1 Merge Checklist (Exact Source Mapping)

### A. Core Runtime Engine (`darkvoid-engine` — VODKA 0.9.0 Base)
Port from `upstream/vodka-src/crates/larp-gpu/src/` and companion crates:
- [ ] **D3D12 Submission & Overlap:** `host.rs`, `host/sendprep.rs`, `host/copy_stream.rs`, `host/sweepfree.rs`, `host/cardwait.rs`, `list.rs`, `list/thin.rs`, `queue.rs`, `queues.rs`, `submitahead.rs`, `submitzones.rs`
- [ ] **Descriptor & Draw Hot Paths:** `descriptor.rs`, `descriptor/host.rs`, `descriptor/stage.rs`, `draw.rs`, `draw/inline_bind.rs`, `draw/water.rs`, `indirect.rs`, `tableslots.rs`, `slotfree.rs`
- [ ] **Frame Pacing & Waitable Timer:** `frame.rs`, `frame/framepace.rs`, `frame/mip_limits.rs`, `framewaits.rs`, `reflex.rs`, `outputrate.rs`
- [ ] **Memory, Slabs & Driver Cache:** `cardmem.rs`, `cardmem/placeline.rs`, `directslab.rs`, `ownedslab.rs`, `poolheap.rs`, `heaps.rs`, `heapfeed.rs`, `heapfeed/direct.rs`, `drivercache.rs`, `cache_gc.rs`, `residency.rs`, `vram.rs`
- [ ] **Hitch Diagnostics:** `host/hitch_detail.rs`, `stall.rs`, `stall/ticks.rs`, `aftermath.rs`, `askwhy.rs`
- [ ] **Companion Crates:** `larp-core`, `larp-pe`, `larp-loader`, `larp-hle`, `larp-shader`, `larp-formats`, `larp-pipeline`, `larp-game`, `larp-ultrawide`, `larp-deflate`, `larp-opus`, `larp-tracy`
- [ ] **Build Flags:** Adopt `lto = "fat"`, `codegen-units = 1`, `-C target-cpu=x86-64-v3`, and `upstream/kelvaroq-src/engine/pgo/build.sh` workflow (re-record `darkvoid.profdata` once merged).

### B. Watchdog & Unified Exit Codes `0–6` (Kelvaroq)
- [ ] Port `upstream/kelvaroq-src/engine/apps/kelvaroq-engine/src/bin/kelvaroq-watch.rs` → `apps/darkvoid-watch/src/main.rs`
- [ ] Wire `darkvoid_config::EngineExitCode` (`0` Normal, `1` Startup, `2` Unsupported PC, `3` Crash, `4` Device Removed, `5` Hang, `6` OOM) into `darkvoid-engine` termination paths and `darkvoid-watch` report writer.
- [ ] Port `upstream/kelvaroq-src/engine/crates/kelvaroq-loader/src/crash/frame_watch.rs` and `data_watch.rs` for 30 s hang attribution.

### C. AMD Indirect-Guard Default-Off Commit (Kelvaroq `233b89f`)
- [ ] Apply default-off behavior from:
  - `upstream/kelvaroq-src/engine/crates/kelvaroq-gpu/src/host/vendor_profile.rs:106` (`row(Lever::IndirectGuard, "KELVAROQ_INDIRECT_GUARD", [Off, Off, Off, Off])`)
  - `upstream/kelvaroq-src/engine/crates/kelvaroq-gpu/src/submission/indirect/guard.rs:49,72,74`
- [ ] Bind to `darkvoid_config::GpuConfig::indirect_guard` (defaults to `false`, `ConfigTier::Debug`, legacy env `KELVAROQ_INDIRECT_GUARD` still honored).

### D. Master Shader Pack (`shaders/replace/`)
- [ ] Import **VODKA 0.9.0** `shaders/replace/` (**110 `.hlsl` files** + shared `.hlsli` headers → 96 root DXILs + `nvidia-od/191ecaed66eea3b1.compute.dxil` = **97 DXILs**).
- [ ] Import **Kelvaroq** toggleable cut directories from `upstream/kelvaroq-src/engine/shaders/replace-dxil/cut/`:
  - `KELVAROQ_DECAL_QUAD_PROJECTION`
  - `KELVAROQ_SHADOW_ATLAS_ORDER`
  - `KELVAROQ_SHADOW_LOOPS`
  - `KELVAROQ_WIDE_TILES`
- [ ] Wire `shaders.cut_toggles` in `darkvoid-config` to override matching root DXILs cleanly for A/B testing.
- [ ] Port VODKA's stale-shader startup check (`upstream/vodka-src/crates/larp-gpu/src/retired_shaders.rs` and `shader_replace.rs`) guarded by `shaders.reject_stale_pack`.

### E. Helper Binaries & Standardized Runtimes
- [ ] Port `upstream/kelvaroq-src/launcher/src/launcher/NvProfile.cs` logic to Rust in `apps/darkvoid-nvprofile/` (1 GiB shader heap, 10 GB driver cache cap).
- [ ] Port headless CLI commands (`list`, `config`, `bench --sweep/--matrix`, `results`, `mcp`) from `upstream/kelvaroq-src/launcher/src/launcher/Cli*.cs` to `apps/darkvoid-cli/`.
- [ ] Standardize runtime downloads on **`SDL3.dll` `3.4.22.0`** and **`VIrage 0.7.3.post1`** (scripts in `upstream/vodka-src/scripts/virage/`).
- [ ] Keep `upstream/vodka-src/scripts/get-runtimes.ps1` pattern so proprietary SDKs (`D3D12`, `DLSS`, `FSR`, `XeSS`, `MFGUnlocker`, optional `dlss-int8`) stay outside the repository.
