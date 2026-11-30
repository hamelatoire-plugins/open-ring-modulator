//! The Hilbert transformer the frequency shifter is built on (ADR 0003): two chains of
//! second-order all-pass sections whose outputs stay 90° apart over most of the audio band.
//!
//! The design is the well-known IIR phase-difference network (published by Olli Niemitalo):
//! each section is `H(z) = (c - z^-2) / (1 - c·z^-2)`, four per chain, and the first chain is
//! delayed by one sample. All-pass filters change only the phase, so both outputs keep the
//! input's level, and nothing is delayed by a block, so there's no latency to report. The
//! price is phase dispersion: the in-phase output isn't the input, only an all-passed copy.

/// The published `a` values of the first chain (the one delayed by a sample, the in-phase
/// part). Each section uses `c = a²`.
const CHAIN_I: [f64; 4] = [0.692_387_8, 0.936_065_432_295_9, 0.988_229_522_686, 0.998_748_845_273_7];
/// The second chain's (the quadrature part).
const CHAIN_Q: [f64; 4] = [0.402_192_116_242_6, 0.856_171_088_242, 0.972_290_954_565_1, 0.995_288_479_127_8];

/// Below this, a state is flushed to zero so silence never decays into denormals.
const TINY: f32 = 1e-20;

/// One section: `y[n] = c·(x[n] + y[n-2]) - x[n-2]`.
#[derive(Clone, Copy, Debug, Default)]
struct Section {
    c: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Section {
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let mut y = self.c * (x + self.y2) - self.x2;
        if y.abs() < TINY {
            y = 0.0;
        }
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hilbert {
    i: [Section; 4],
    q: [Section; 4],
    /// The first chain's last output, for its one-sample delay.
    i_delay: f32,
}

impl Default for Hilbert {
    fn default() -> Self {
        Self {
            i: CHAIN_I.map(|a| Section { c: (a * a) as f32, ..Default::default() }),
            q: CHAIN_Q.map(|a| Section { c: (a * a) as f32, ..Default::default() }),
            i_delay: 0.0,
        }
    }
}

impl Hilbert {
    /// Returns the in-phase and quadrature parts of the next sample: the analytic signal
    /// `i - j·q`: for a cosine in, `i` is a cosine and `q` runs 90° ahead of it.
    #[inline]
    pub fn process(&mut self, x: f32) -> (f32, f32) {
        let i = self.i.iter_mut().fold(x, |s, section| section.process(s));
        let q = self.q.iter_mut().fold(x, |s, section| section.process(s));
        let delayed = self.i_delay;
        self.i_delay = i;
        (delayed, q)
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// The two outputs' phase difference for a sine at `hz`, in degrees, after it settles.
    fn phase_difference(hz: f64, sample_rate: f64) -> (f64, f64, f64) {
        let mut h = Hilbert::default();
        let n = (sample_rate * 2.0) as usize;
        let (mut ii, mut qq, mut iq, mut cross) = (0.0, 0.0, 0.0, 0.0);
        let mut prev_q = 0.0;
        for k in 0..n {
            let x = (TAU * hz * k as f64 / sample_rate).sin() as f32;
            let (i, q) = h.process(x);
            if k > n / 2 {
                ii += (i * i) as f64;
                qq += (q * q) as f64;
                iq += (i * q) as f64;
                // The sign of the rotation: positive when q follows i.
                cross += (i as f64) * (q as f64 - prev_q);
            }
            prev_q = q as f64;
        }
        let cos = iq / (ii * qq).sqrt();
        let degrees = cos.clamp(-1.0, 1.0).acos().to_degrees() * cross.signum();
        (degrees, (ii / qq).sqrt(), cross)
    }

    #[test]
    fn the_outputs_are_90_degrees_apart_across_the_band() {
        for sample_rate in [44_100.0, 48_000.0, 96_000.0] {
            for hz in [40.0, 100.0, 440.0, 1_000.0, 5_000.0, 15_000.0] {
                let (degrees, ratio, _) = phase_difference(hz, sample_rate);
                assert!((degrees.abs() - 90.0).abs() < 2.0, "{hz} Hz at {sample_rate}: {degrees}°");
                assert!((ratio - 1.0).abs() < 0.01, "{hz} Hz at {sample_rate}: level ratio {ratio}");
            }
        }
    }

    #[test]
    fn the_quadrature_always_lags_the_same_way() {
        let signs: Vec<f64> = [50.0, 500.0, 5_000.0].iter().map(|&hz| phase_difference(hz, 48_000.0).0.signum()).collect();
        assert!(signs.iter().all(|&s| s == signs[0]), "{signs:?}");
    }

    #[test]
    fn silence_flushes_to_zero() {
        let mut h = Hilbert::default();
        h.process(1.0);
        for _ in 0..2_000_000 {
            h.process(0.0);
        }
        assert_eq!(h.process(0.0), (0.0, 0.0));
    }
}
