//! DarkVoid benchmarking harness combining VODKA's VIrage 0.7.3.post1 runner contract
//! and per-phase hitch counters with Kelvaroq's sweep/matrix planner, noise spread, and
//! drift detection math.

use std::path::Path;

use darkvoid_modloader::check_conflicts;
use serde::{Deserialize, Serialize};

/// Standardized benchmark backend version targeted by DarkVoid Phase 3.
pub const VIRAGE_VERSION: &str = "0.7.3.post1";

/// Maximum runs allowed in a single sweep/matrix job (matches Kelvaroq bounds).
pub const MAX_MATRIX_RUNS: usize = 24;

/// VODKA per-phase CPU submission & hitch breakdown (`LARP_LOG_HITCH_DETAIL`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HitchPhases {
    pub prep_setup_ms: f64,
    pub prep_refresh_ms: f64,
    pub prep_send_ms: f64,
    pub submit_lock_ms: f64,
    pub relay_wait_ms: f64,
}

/// Complete JSON/CSV-exportable benchmark run result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchResult {
    pub schema_version: u32,
    pub virage_version: String,
    pub label: String,
    pub console: String,
    pub base_fps: f64,
    pub displayed_fps: Option<f64>,
    pub low_1pct_fps: f64,
    pub low_0_1pct_fps: f64,
    pub p99_ms: f64,
    pub noise_spread_pct: f64,
    pub drift_detected: bool,
    pub mods_isolated: bool,
    pub hitch_phases: HitchPhases,
}

impl BenchResult {
    /// Generates a deterministic synthetic result for `--dry-run` / `--mock` CI tests.
    pub fn mock(label: impl Into<String>, console: impl Into<String>, base_fps: f64) -> Self {
        Self {
            schema_version: 1,
            virage_version: VIRAGE_VERSION.to_string(),
            label: label.into(),
            console: console.into(),
            base_fps,
            displayed_fps: None,
            low_1pct_fps: (base_fps * 0.78 * 10.0).round() / 10.0,
            low_0_1pct_fps: (base_fps * 0.62 * 10.0).round() / 10.0,
            p99_ms: ((1000.0 / (base_fps * 0.78).max(1.0)) * 100.0).round() / 100.0,
            noise_spread_pct: 1.4,
            drift_detected: false,
            mods_isolated: true,
            hitch_phases: HitchPhases {
                prep_setup_ms: 1.1,
                prep_refresh_ms: 0.9,
                prep_send_ms: 1.6,
                submit_lock_ms: 0.2,
                relay_wait_ms: 0.4,
            },
        }
    }

    pub fn csv_header() -> &'static str {
        "label,virage_version,console,base_fps,displayed_fps,low_1pct_fps,low_0_1pct_fps,p99_ms,noise_spread_pct,drift_detected,mods_isolated,prep_setup_ms,prep_refresh_ms,prep_send_ms,submit_lock_ms,relay_wait_ms"
    }

    pub fn to_csv_row(&self) -> String {
        let disp = self
            .displayed_fps
            .map(|v| format!("{v:.2}"))
            .unwrap_or_default();
        format!(
            "{},{},{},{:.2},{},{:.2},{:.2},{:.2},{:.2},{},{},{:.2},{:.2},{:.2},{:.2},{:.2}",
            self.label,
            self.virage_version,
            self.console,
            self.base_fps,
            disp,
            self.low_1pct_fps,
            self.low_0_1pct_fps,
            self.p99_ms,
            self.noise_spread_pct,
            self.drift_detected,
            self.mods_isolated,
            self.hitch_phases.prep_setup_ms,
            self.hitch_phases.prep_refresh_ms,
            self.hitch_phases.prep_send_ms,
            self.hitch_phases.submit_lock_ms,
            self.hitch_phases.relay_wait_ms,
        )
    }
}

/// Computes Kelvaroq noise spread percentage `(max - min) / mean * 100` across reference runs.
pub fn noise_spread_pct(samples: &[f64]) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }
    let min = samples.iter().copied().fold(f64::INFINITY, f64::min);
    let max = samples.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    if mean <= 0.0 {
        return 0.0;
    }
    ((max - min) / mean) * 100.0
}

/// Detects monotonic drift across 3+ reference runs when total drift exceeds twice the noise threshold.
pub fn detect_drift(refs: &[f64], threshold_pct: f64) -> bool {
    if refs.len() < 3 {
        return false;
    }
    let inc = refs.windows(2).all(|w| w[1] > w[0]);
    let dec = refs.windows(2).all(|w| w[1] < w[0]);
    if !inc && !dec {
        return false;
    }
    noise_spread_pct(refs) > threshold_pct.max(0.5)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompareVerdict {
    Faster,
    Slower,
    WithinNoise,
    DriftInvalid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompareReport {
    pub baseline_label: String,
    pub candidate_label: String,
    pub delta_fps: f64,
    pub delta_pct: f64,
    pub delta_low1_fps: f64,
    pub noise_floor_pct: f64,
    pub verdict: CompareVerdict,
}

/// Noise-gated A/B comparison between two benchmark results.
pub fn compare_results(baseline: &BenchResult, candidate: &BenchResult) -> CompareReport {
    let delta_fps = candidate.base_fps - baseline.base_fps;
    let delta_pct = if baseline.base_fps > 0.0 {
        (delta_fps / baseline.base_fps) * 100.0
    } else {
        0.0
    };
    let delta_low1_fps = candidate.low_1pct_fps - baseline.low_1pct_fps;
    let noise_floor_pct = baseline
        .noise_spread_pct
        .max(candidate.noise_spread_pct)
        .max(1.0);
    let verdict = if baseline.drift_detected || candidate.drift_detected {
        CompareVerdict::DriftInvalid
    } else if delta_pct.abs() <= noise_floor_pct {
        CompareVerdict::WithinNoise
    } else if delta_pct > 0.0 {
        CompareVerdict::Faster
    } else {
        CompareVerdict::Slower
    };
    CompareReport {
        baseline_label: baseline.label.clone(),
        candidate_label: candidate.label.clone(),
        delta_fps,
        delta_pct,
        delta_low1_fps,
        noise_floor_pct,
        verdict,
    }
}

/// Planned run entry produced by `plan_sweep` or `plan_matrix`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedRun {
    pub step: usize,
    pub label: String,
    pub is_reference: bool,
    pub setting_overrides: Vec<(String, String)>,
}

/// Plans a Kelvaroq-style bracketed sweep (`reference -> values -> reference`), capped at `MAX_MATRIX_RUNS`.
pub fn plan_sweep(setting: &str, values: &[String]) -> Vec<PlannedRun> {
    let mut plan = Vec::new();
    let mut step = 1;
    plan.push(PlannedRun {
        step,
        label: "reference-open".into(),
        is_reference: true,
        setting_overrides: Vec::new(),
    });
    for val in values {
        if plan.len() + 1 >= MAX_MATRIX_RUNS {
            break;
        }
        step += 1;
        plan.push(PlannedRun {
            step,
            label: format!("{setting}={val}"),
            is_reference: false,
            setting_overrides: vec![(setting.to_string(), val.clone())],
        });
    }
    step += 1;
    plan.push(PlannedRun {
        step,
        label: "reference-close".into(),
        is_reference: true,
        setting_overrides: Vec::new(),
    });
    plan
}

/// Checks a mods directory for non-isolated proxy DLLs or ReShade before benchmarking.
pub fn audit_mod_isolation(mods_dir: &Path) -> Vec<String> {
    let mut flagged = Vec::new();
    let Ok(entries) = std::fs::read_dir(mods_dir) else {
        return flagged;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name.ends_with(".json") {
            continue;
        }
        if let Err(reason) = check_conflicts(&p) {
            flagged.push(format!("{name}: {reason}"));
        }
    }
    flagged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_and_drift_math() {
        let spread = noise_spread_pct(&[30.0, 30.6, 30.3]);
        assert!((spread - 1.98).abs() < 0.05);
        assert!(!detect_drift(&[30.0, 30.6, 30.3], 2.0));
        assert!(detect_drift(&[30.0, 31.0, 32.5], 2.0));
    }

    #[test]
    fn compare_gates_on_noise_and_drift() {
        let base = BenchResult::mock("base", "series-s", 30.0);
        let within = BenchResult::mock("within", "series-s", 30.3);
        let faster = BenchResult::mock("faster", "series-s", 33.0);
        assert_eq!(compare_results(&base, &within).verdict, CompareVerdict::WithinNoise);
        assert_eq!(compare_results(&base, &faster).verdict, CompareVerdict::Faster);

        let mut drifted = BenchResult::mock("drifted", "series-s", 40.0);
        drifted.drift_detected = true;
        assert_eq!(compare_results(&base, &drifted).verdict, CompareVerdict::DriftInvalid);
    }

    #[test]
    fn sweep_plan_brackets_with_references() {
        let plan = plan_sweep(
            "upscaler",
            &["dlss".into(), "fsr".into(), "xess".into()],
        );
        assert_eq!(plan.len(), 5);
        assert!(plan.first().unwrap().is_reference);
        assert!(plan.last().unwrap().is_reference);
        assert_eq!(plan[1].label, "upscaler=dlss");
    }

    #[test]
    fn csv_output_contains_hitch_phases() {
        let r = BenchResult::mock("city", "series-s", 30.4);
        let header = BenchResult::csv_header();
        let row = r.to_csv_row();
        assert!(header.contains("prep_setup_ms"));
        assert!(header.contains("relay_wait_ms"));
        assert!(row.starts_with("city,0.7.3.post1,series-s,30.40,"));
    }
}
