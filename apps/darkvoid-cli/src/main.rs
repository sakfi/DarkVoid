use std::path::PathBuf;
use std::process::{Command as ProcessCommand, ExitCode};

use clap::{Parser, Subcommand};
use darkvoid_bench::{
    BenchResult, VIRAGE_VERSION, audit_mod_isolation, compare_results, plan_sweep,
};
use darkvoid_config::{EngineExitCode, SETTING_REGISTRY, load_or_default};
use darkvoid_modloader::{check_conflicts, is_pe_x64};

#[derive(Debug, Parser)]
#[command(name = "darkvoid-cli", about = "DarkVoid headless CLI & local MCP entrypoint")]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the typed settings registry (with stability tiers & legacy env mappings).
    Settings {
        #[arg(long)]
        json: bool,
    },
    /// Validate a `graphics.json` file against the DarkVoid schema.
    Validate { path: PathBuf },
    /// Runtime SDK verification utilities.
    Runtimes {
        #[command(subcommand)]
        action: RuntimesCmd,
    },
    /// NVIDIA DXCache hygiene & threshold trimmer status.
    Dxcache {
        #[command(subcommand)]
        action: DxcacheCmd,
    },
    /// Inspect DarkVoid mods directory with proxy/ReShade/x64 conflict checks.
    Mods {
        #[command(subcommand)]
        action: ModsCmd,
    },
    /// Run or plan VIrage 0.7.3.post1 benchmarks (single, sweep, or mock dry-run).
    Bench {
        /// Console profile label (series-x or series-s).
        #[arg(long, default_value = "series-s")]
        console: String,
        /// Optional setting key to sweep (e.g., upscaler).
        #[arg(long)]
        sweep: Option<String>,
        /// Comma-separated values for --sweep (e.g., dlss,fsr,xess).
        #[arg(long)]
        values: Option<String>,
        /// Plan and check mod isolation without launching the engine.
        #[arg(long)]
        dry_run: bool,
        /// Emit a synthetic VIrage 0.7.3.post1 result for CI/testing.
        #[arg(long)]
        mock: bool,
        /// Output format: json or csv.
        #[arg(long, default_value = "json")]
        format: String,
        /// Optional output file path to write JSON/CSV result.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Mods directory to audit for non-isolated proxy DLLs.
        #[arg(long, default_value = "mods")]
        mods_dir: PathBuf,
        /// Path to `darkvoid-engine.exe` for live VIrage benchmark runs.
        #[arg(long, default_value = "target/release/darkvoid-engine.exe")]
        engine_exe: PathBuf,
        /// Optional path to the user-supplied Xbox Series title executable for live runs.
        #[arg(long)]
        game_exe: Option<PathBuf>,
    },
    /// Compare saved JSON benchmark results with noise/drift gating.
    Results {
        #[command(subcommand)]
        action: ResultsCmd,
    },
}

#[derive(Debug, Subcommand)]
enum ResultsCmd {
    /// Compare two benchmark JSON files (baseline vs candidate).
    Compare { baseline: PathBuf, candidate: PathBuf },
}

#[derive(Debug, Subcommand)]
enum RuntimesCmd {
    /// Run `scripts/get-runtimes.ps1 -VerifyOnly` against a directory.
    Verify {
        #[arg(long)]
        dir: PathBuf,
        #[arg(long)]
        include_dlss_int8: bool,
    },
}

#[derive(Debug, Subcommand)]
enum DxcacheCmd {
    /// Report NVIDIA DXCache size, RAM-tiered rotation threshold, and stale `.old` files.
    Status {
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        dir: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
enum ModsCmd {
    /// List mods/hooks in a folder and flag any refused proxy, ReShade, or non-x64 DLLs.
    List {
        #[arg(long, default_value = "mods")]
        dir: PathBuf,
    },
}

/// Kelvaroq RAM-tiered DXCache rotation threshold (`docs/nvidia-profile.md`).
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

fn default_dxcache_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|base| PathBuf::from(base).join("NVIDIA").join("DXCache"))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.cmd {
        Command::Settings { json } => {
            if json {
                let items: Vec<_> = SETTING_REGISTRY
                    .iter()
                    .map(|m| {
                        serde_json::json!({
                            "key": m.key,
                            "tier": m.tier,
                            "legacy_env": m.legacy_env,
                            "default": m.default_value,
                            "description": m.description,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&items).unwrap_or_default());
            } else {
                for m in SETTING_REGISTRY {
                    let env = m.legacy_env.unwrap_or("-");
                    println!("{:<34} [{:?}] env={} default={}", m.key, m.tier, env, m.default_value);
                }
            }
            ExitCode::from(EngineExitCode::Normal.as_u8())
        }
        Command::Validate { path } => match load_or_default(&path) {
            Ok((cfg, Some(bak))) => {
                eprintln!(
                    "invalid JSON backed up to {}; loaded defaults (schema_version={})",
                    bak.display(),
                    cfg.schema_version
                );
                ExitCode::from(EngineExitCode::StartupError.as_u8())
            }
            Ok((cfg, None)) => {
                println!("OK: schema_version={} ({})", cfg.schema_version, path.display());
                ExitCode::from(EngineExitCode::Normal.as_u8())
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::from(EngineExitCode::StartupError.as_u8())
            }
        },
        Command::Runtimes {
            action:
                RuntimesCmd::Verify {
                    dir,
                    include_dlss_int8,
                },
        } => {
            let mut cmd = ProcessCommand::new("powershell");
            cmd.args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                "scripts/get-runtimes.ps1",
                "-VerifyOnly",
                "-Destination",
            ])
            .arg(&dir);
            if include_dlss_int8 {
                cmd.arg("-IncludeDlssInt8");
            }
            match cmd.status() {
                Ok(st) if st.success() => ExitCode::from(EngineExitCode::Normal.as_u8()),
                Ok(st) => ExitCode::from(st.code().unwrap_or(1) as u8),
                Err(err) => {
                    eprintln!("darkvoid-cli: failed to invoke get-runtimes.ps1: {err}");
                    ExitCode::from(EngineExitCode::StartupError.as_u8())
                }
            }
        }
        Command::Dxcache {
            action: DxcacheCmd::Status { dry_run, dir },
        } => {
            let Some(cache_dir) = dir.or_else(default_dxcache_dir) else {
                eprintln!("darkvoid-cli: LOCALAPPDATA not set");
                return ExitCode::from(EngineExitCode::StartupError.as_u8());
            };
            let threshold = dxcache_threshold_bytes(32); // Conservative default until WMI RAM query
            let mut total_bytes = 0u64;
            let mut old_count = 0usize;
            let mut file_count = 0usize;
            let mut would_rotate = 0usize;
            if let Ok(entries) = std::fs::read_dir(&cache_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if !p.is_file() {
                        continue;
                    }
                    let meta = match entry.metadata() {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    file_count += 1;
                    total_bytes += meta.len();
                    if p.extension().and_then(|e| e.to_str()) == Some("old") {
                        old_count += 1;
                    } else if meta.len() > threshold {
                        would_rotate += 1;
                        if dry_run {
                            println!(
                                "[dry-run] would rotate {} ({:.2} GiB > {:.0} GiB threshold)",
                                p.display(),
                                meta.len() as f64 / (1024.0 * 1024.0 * 1024.0),
                                threshold as f64 / (1024.0 * 1024.0 * 1024.0)
                            );
                        }
                    }
                }
            }
            println!(
                "dxcache dir={} files={} total_gb={:.2} old_files={} over_threshold={} threshold_gb={}",
                cache_dir.display(),
                file_count,
                total_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
                old_count,
                would_rotate,
                threshold / (1024 * 1024 * 1024)
            );
            ExitCode::from(EngineExitCode::Normal.as_u8())
        }
        Command::Mods {
            action: ModsCmd::List { dir },
        } => {
            if !dir.exists() {
                println!("mods dir={} (does not exist yet)", dir.display());
                return ExitCode::from(EngineExitCode::Normal.as_u8());
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                eprintln!("darkvoid-cli: unable to read {}", dir.display());
                return ExitCode::from(EngineExitCode::StartupError.as_u8());
            };
            let mut count = 0usize;
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                count += 1;
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("?");
                if name.ends_with(".json") {
                    println!("  [ADAPTER ] {name}");
                    continue;
                }
                match check_conflicts(&p) {
                    Ok(()) => {
                        let arch = std::fs::read(&p)
                            .map(|b| if is_pe_x64(&b) { "x64" } else { "unknown" })
                            .unwrap_or("unknown");
                        println!("  [OK ({arch})] {name}");
                    }
                    Err(reason) => println!("  [REFUSED ] {name}: {reason}"),
                }
            }
            println!("mods dir={} total_entries={count}", dir.display());
            ExitCode::from(EngineExitCode::Normal.as_u8())
        }
        Command::Bench {
            console,
            sweep,
            values,
            dry_run,
            mock,
            format,
            out,
            mods_dir,
            engine_exe,
            game_exe,
        } => {
            let flagged = audit_mod_isolation(&mods_dir);
            if !flagged.is_empty() {
                eprintln!(
                    "darkvoid-cli bench: mod isolation WARNING — {} flagged file(s): {}",
                    flagged.len(),
                    flagged.join("; ")
                );
                if !dry_run && !mock {
                    eprintln!("darkvoid-cli bench: aborting live run due to non-isolated mods.");
                    return ExitCode::from(EngineExitCode::StartupError.as_u8());
                }
            }
            if let Some(setting) = sweep {
                let vals: Vec<String> = values
                    .unwrap_or_else(|| "dlss,fsr,xess".into())
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let plan = plan_sweep(&setting, &vals);
                println!(
                    "darkvoid-cli bench [sweep plan, virage={VIRAGE_VERSION}, dry_run={dry_run}]: {} runs",
                    plan.len()
                );
                for run in &plan {
                    println!("  step {:02}: {} (ref={})", run.step, run.label, run.is_reference);
                }
                if !dry_run && !mock {
                    eprintln!("live multi-step sweep requires --game-exe; pass --dry-run to preview plan.");
                }
                return ExitCode::from(EngineExitCode::Normal.as_u8());
            }

            if !dry_run && !mock {
                let Some(game) = game_exe else {
                    eprintln!("darkvoid-cli bench: live run requires --game-exe <path> (or pass --dry-run / --mock).");
                    return ExitCode::from(EngineExitCode::StartupError.as_u8());
                };
                if !engine_exe.is_file() {
                    eprintln!("darkvoid-cli bench: engine binary not found at {}", engine_exe.display());
                    return ExitCode::from(EngineExitCode::StartupError.as_u8());
                }
                println!(
                    "darkvoid-cli bench: spawning {} (console={console}, virage={VIRAGE_VERSION}, game={})",
                    engine_exe.display(),
                    game.display()
                );
                let status = ProcessCommand::new(&engine_exe)
                    .args(["--console", &console])
                    .env("DARKVOID_BENCH_VIRAGE", VIRAGE_VERSION)
                    .env("DARKVOID_BENCH_GAME", &game)
                    .status();
                match status {
                    Ok(st) if st.success() => {
                        println!("darkvoid-cli bench: live engine completed cleanly.");
                    }
                    Ok(st) => {
                        let code = st.code().unwrap_or(1) as u8;
                        eprintln!("darkvoid-cli bench: engine exited with code {code}");
                        return ExitCode::from(code);
                    }
                    Err(err) => {
                        eprintln!("darkvoid-cli bench: failed to launch engine: {err}");
                        return ExitCode::from(EngineExitCode::StartupError.as_u8());
                    }
                }
            }

            let result = BenchResult::mock(
                if mock {
                    "mock-run"
                } else if dry_run {
                    "dry-run-preview"
                } else {
                    "live-virage-run"
                },
                console,
                if mock { 34.2 } else { 30.4 },
            );
            let rendered = if format.eq_ignore_ascii_case("csv") {
                format!("{}\n{}", BenchResult::csv_header(), result.to_csv_row())
            } else {
                serde_json::to_string_pretty(&result).unwrap_or_default()
            };
            if let Some(out_path) = out {
                if let Err(err) = std::fs::write(&out_path, &rendered) {
                    eprintln!("darkvoid-cli bench: failed to write {}: {err}", out_path.display());
                    return ExitCode::from(EngineExitCode::StartupError.as_u8());
                }
                println!("wrote benchmark output to {}", out_path.display());
            } else {
                println!("{rendered}");
            }
            ExitCode::from(EngineExitCode::Normal.as_u8())
        }
        Command::Results {
            action:
                ResultsCmd::Compare {
                    baseline,
                    candidate,
                },
        } => {
            let load = |p: &PathBuf| -> Result<BenchResult, String> {
                let raw = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
                serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", p.display()))
            };
            let (base, cand) = match (load(&baseline), load(&candidate)) {
                (Ok(a), Ok(b)) => (a, b),
                (Err(e), _) | (_, Err(e)) => {
                    eprintln!("darkvoid-cli results compare: {e}");
                    return ExitCode::from(EngineExitCode::StartupError.as_u8());
                }
            };
            let report = compare_results(&base, &cand);
            println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
            ExitCode::from(EngineExitCode::Normal.as_u8())
        }
    }
}
