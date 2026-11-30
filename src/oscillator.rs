//! The carrier oscillator: a phase from 0 to 1 and the waveforms read from it. The square and
//! the saw are band-limited with polyBLEP corrections (ADR 0004), since a ring modulator turns
//! every alias of the carrier into an audible sideband.

use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waveform {
    Sine,
    Triangle,
    Square,
    Saw,
}

/// The polyBLEP residual at phase `t` (0 to 1) for a step of +2 at phase 0, where `dt` is the
/// phase step per sample.
#[inline]
fn poly_blep(t: f64, dt: f64) -> f64 {
    if dt <= 0.0 {
        0.0
    } else if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// The waveform's value at `phase` (0 to 1), -1 to 1. Each starts at 0 or its rising edge, so
/// every shape lines up with the sine. `dt` is the phase step per sample, for band-limiting.
#[inline]
pub fn waveform_value(waveform: Waveform, phase: f64, dt: f64) -> f32 {
    let t = phase.rem_euclid(1.0);
    let dt = dt.abs().min(0.5);
    let v = match waveform {
        Waveform::Sine => (TAU * t).sin(),
        Waveform::Triangle => {
            let u = (t + 0.25).rem_euclid(1.0);
            if u < 0.5 {
                4.0 * u - 1.0
            } else {
                3.0 - 4.0 * u
            }
        }
        Waveform::Square => {
            let naive = if t < 0.5 { 1.0 } else { -1.0 };
            naive + poly_blep(t, dt) - poly_blep((t + 0.5).rem_euclid(1.0), dt)
        }
        Waveform::Saw => {
            // Rising from 0 at the start, jumping down at the half cycle.
            let u = (t + 0.5).rem_euclid(1.0);
            2.0 * u - 1.0 - poly_blep(u, dt)
        }
    };
    v as f32
}

/// A running phase. The step is set every sample, so the frequency can glide or be modulated.
#[derive(Clone, Copy, Debug, Default)]
pub struct Phase {
    /// 0 to 1.
    phase: f64,
}

impl Phase {
    pub fn get(&self) -> f64 {
        self.phase
    }

    /// Moves on by `step` cycles (negative runs backwards) and returns the phase before it.
    #[inline]
    pub fn advance(&mut self, step: f64) -> f64 {
        let now = self.phase;
        self.phase = (self.phase + step).rem_euclid(1.0);
        now
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_start_at_zero_and_peak_at_a_quarter() {
        for w in [Waveform::Sine, Waveform::Triangle] {
            assert!(waveform_value(w, 0.0, 0.0).abs() < 1e-6);
            assert!((waveform_value(w, 0.25, 0.0) - 1.0).abs() < 1e-6);
            assert!((waveform_value(w, 0.75, 0.0) + 1.0).abs() < 1e-6);
        }
        assert_eq!(waveform_value(Waveform::Square, 0.25, 0.001), 1.0);
        assert_eq!(waveform_value(Waveform::Square, 0.75, 0.001), -1.0);
        assert!(waveform_value(Waveform::Saw, 0.0, 0.001).abs() < 1e-6);
        assert!((waveform_value(Waveform::Saw, 0.25, 0.001) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn every_shape_stays_in_range_and_averages_zero() {
        for w in [Waveform::Sine, Waveform::Triangle, Waveform::Square, Waveform::Saw] {
            let dt = 1.0 / 97.0;
            let mut sum = 0.0;
            for k in 0..97 * 10 {
                let v = waveform_value(w, k as f64 * dt, dt);
                assert!(v.abs() <= 1.0001, "{w:?} {v}");
                sum += v as f64;
            }
            assert!((sum / 970.0).abs() < 0.01, "{w:?} mean {}", sum / 970.0);
        }
    }

    #[test]
    fn blep_softens_the_steps() {
        // The naive square jumps straight from 1 to -1; the band-limited one eases in and out.
        let dt = 0.01;
        let before = waveform_value(Waveform::Square, 0.5 - dt * 0.5, dt);
        let after = waveform_value(Waveform::Square, 0.5 + dt * 0.5, dt);
        assert!(before < 0.9 && after > -0.9, "{before} {after}");
    }

    #[test]
    fn phase_wraps_both_ways() {
        let mut p = Phase::default();
        p.advance(0.75);
        p.advance(0.5);
        assert!((p.get() - 0.25).abs() < 1e-12);
        p.advance(-0.5);
        assert!((p.get() - 0.75).abs() < 1e-12);
    }
}
