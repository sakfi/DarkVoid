//! DarkVoid Phase 4 — Per-Scene Dynamic Headroom Auto-Scaler.
//!
//! Consumes real-time frame-time and hitch-phase telemetry (`prep_send_ms`, `relay_wait_ms`)
//! to smoothly adjust internal render scale only during sustained GPU-bound misses while
//! ignoring single-frame spikes and CPU/submission-bound stalls.

use darkvoid_bench::HitchPhases;
use darkvoid_config::AutoScalerConfig;

/// Per-frame telemetry sample fed into the auto-scaler controller.
#[derive(Debug, Clone, Copy)]
pub struct FrameSample {
    pub frame_ms: f64,
    pub p99_ms: f64,
    pub prep_send_ms: f64,
    pub relay_wait_ms: f64,
}

impl FrameSample {
    pub fn from_phases(frame_ms: f64, p99_ms: f64, phases: &HitchPhases) -> Self {
        Self {
            frame_ms,
            p99_ms,
            prep_send_ms: phases.prep_send_ms,
            relay_wait_ms: phases.relay_wait_ms,
        }
    }
}

/// Action returned on each tick by [`AutoScaler::update`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScaleAction {
    Hold { scale: f32 },
    Adjust { from: f32, to: f32, reason: AdjustReason },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustReason {
    GpuBoundStepDown,
    HeadroomStepUp,
}

/// Stateful dynamic render-scale controller with hysteresis, cooldown, and spike filtering.
pub struct AutoScaler {
    enabled: bool,
    target_ms: f64,
    min_scale: f32,
    max_scale: f32,
    step_down: f32,
    step_up: f32,
    hysteresis_frames: u32,
    cooldown_frames: u32,
    current_scale: f32,
    ema_ms: f64,
    miss_streak: u32,
    headroom_streak: u32,
    cooldown_left: u32,
}

impl AutoScaler {
    pub fn from_config(cfg: &AutoScalerConfig) -> Self {
        let min_s = (cfg.min_render_scale_pct.clamp(50, 100) as f32) / 100.0;
        let max_s = (cfg.max_render_scale_pct.clamp(50, 100) as f32) / 100.0;
        let (min_scale, max_scale) = if min_s <= max_s {
            (min_s, max_s)
        } else {
            (max_s, min_s)
        };
        let target_ms = 1000.0 / (cfg.target_fps.max(15) as f64);
        Self {
            enabled: cfg.enabled,
            target_ms,
            min_scale,
            max_scale,
            step_down: 0.05,
            step_up: 0.025,
            hysteresis_frames: cfg.hysteresis_frames.max(1),
            cooldown_frames: cfg.cooldown_frames,
            current_scale: max_scale,
            ema_ms: target_ms,
            miss_streak: 0,
            headroom_streak: 0,
            cooldown_left: 0,
        }
    }

    pub fn current_scale(&self) -> f32 {
        self.current_scale
    }

    pub fn update(&mut self, sample: FrameSample) -> ScaleAction {
        if !self.enabled || !sample.frame_ms.is_finite() || sample.frame_ms <= 0.0 {
            return ScaleAction::Hold {
                scale: self.current_scale,
            };
        }

        // Clamp extreme single-frame spikes so one loading hitch never pollutes the EMA.
        let clamped_ms = sample.frame_ms.min(self.target_ms * 2.5);
        self.ema_ms = self.ema_ms * 0.90 + clamped_ms * 0.10;

        if self.cooldown_left > 0 {
            self.cooldown_left -= 1;
            return ScaleAction::Hold {
                scale: self.current_scale,
            };
        }

        // Avoid stepping down resolution when the frame is clearly CPU/submission-bound.
        let cpu_overhead_ms = sample.prep_send_ms + sample.relay_wait_ms;
        let cpu_bound = cpu_overhead_ms > self.target_ms * 0.45;

        let over_budget = self.ema_ms > self.target_ms * 1.08;
        let has_headroom = self.ema_ms < self.target_ms * 0.85 && sample.p99_ms < self.target_ms * 1.05;

        if over_budget && !cpu_bound {
            self.miss_streak += 1;
            self.headroom_streak = 0;
        } else if has_headroom {
            self.headroom_streak += 1;
            self.miss_streak = 0;
        } else {
            self.miss_streak = self.miss_streak.saturating_sub(1);
            self.headroom_streak = self.headroom_streak.saturating_sub(1);
        }

        if self.miss_streak >= self.hysteresis_frames && self.current_scale > self.min_scale {
            let from = self.current_scale;
            let to = (from - self.step_down).max(self.min_scale);
            self.current_scale = to;
            self.miss_streak = 0;
            self.cooldown_left = self.cooldown_frames;
            return ScaleAction::Adjust {
                from,
                to,
                reason: AdjustReason::GpuBoundStepDown,
            };
        }

        if self.headroom_streak >= self.hysteresis_frames && self.current_scale < self.max_scale {
            let from = self.current_scale;
            let to = (from + self.step_up).min(self.max_scale);
            self.current_scale = to;
            self.headroom_streak = 0;
            self.cooldown_left = self.cooldown_frames;
            return ScaleAction::Adjust {
                from,
                to,
                reason: AdjustReason::HeadroomStepUp,
            };
        }

        ScaleAction::Hold {
            scale: self.current_scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_cfg() -> AutoScalerConfig {
        AutoScalerConfig {
            enabled: true,
            target_fps: 60, // 16.67 ms target
            min_render_scale_pct: 50,
            max_render_scale_pct: 100,
            hysteresis_frames: 20,
            cooldown_frames: 10,
        }
    }

    #[test]
    fn steady_frames_hold_max_scale() {
        let mut s = AutoScaler::from_config(&test_cfg());
        for _ in 0..200 {
            let a = s.update(FrameSample {
                frame_ms: 16.4,
                p99_ms: 17.0,
                prep_send_ms: 1.5,
                relay_wait_ms: 0.4,
            });
            assert!(matches!(a, ScaleAction::Hold { .. }));
        }
        assert!((s.current_scale() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn single_frame_spike_is_ignored() {
        let mut s = AutoScaler::from_config(&test_cfg());
        for _ in 0..50 {
            s.update(FrameSample {
                frame_ms: 16.0,
                p99_ms: 16.8,
                prep_send_ms: 1.5,
                relay_wait_ms: 0.4,
            });
        }
        let a = s.update(FrameSample {
            frame_ms: 150.0, // huge loading hitch
            p99_ms: 150.0,
            prep_send_ms: 1.5,
            relay_wait_ms: 0.4,
        });
        assert!(matches!(a, ScaleAction::Hold { .. }));
        assert!((s.current_scale() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn cpu_bound_stall_does_not_drop_render_scale() {
        let mut s = AutoScaler::from_config(&test_cfg());
        for _ in 0..100 {
            let a = s.update(FrameSample {
                frame_ms: 28.0,
                p99_ms: 30.0,
                prep_send_ms: 6.5, // > 45% of 16.67ms when combined
                relay_wait_ms: 3.0,
            });
            assert!(matches!(a, ScaleAction::Hold { .. }));
        }
        assert!((s.current_scale() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn sustained_city_drop_steps_down_then_recovers() {
        let mut s = AutoScaler::from_config(&test_cfg());
        let mut stepped_down = false;
        for _ in 0..120 {
            if let ScaleAction::Adjust { reason, .. } = s.update(FrameSample {
                frame_ms: 24.0,
                p99_ms: 26.0,
                prep_send_ms: 1.6,
                relay_wait_ms: 0.4,
            }) {
                if reason == AdjustReason::GpuBoundStepDown {
                    stepped_down = true;
                }
            }
        }
        assert!(stepped_down);
        let low = s.current_scale();
        assert!(low < 1.0 && low >= 0.5);

        let mut recovered = false;
        for _ in 0..200 {
            if let ScaleAction::Adjust { reason, .. } = s.update(FrameSample {
                frame_ms: 12.0,
                p99_ms: 13.5,
                prep_send_ms: 1.2,
                relay_wait_ms: 0.3,
            }) {
                if reason == AdjustReason::HeadroomStepUp {
                    recovered = true;
                }
            }
        }
        assert!(recovered);
        assert!(s.current_scale() > low);
    }
}
