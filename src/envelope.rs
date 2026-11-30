//! The envelope follower: the input's peak level, smoothed with an attack and a release, turned
//! into a 0-to-1 amount that moves the carrier (ADR 0005). Adapted from Open Auto Filter.

/// The level range the follower maps to 0..1, in dB below full scale: -48 dBFS and below is
/// 0, 0 dBFS is 1. Working in dB makes a quiet part move the carrier as audibly as a loud one.
pub const RANGE_DB: f32 = 48.0;

/// The one-pole coefficient that reaches 63 % of a step in `ms`.
pub fn coefficient(ms: f32, sample_rate: f32) -> f32 {
    let samples = (ms.max(0.01) * 0.001 * sample_rate).max(1.0);
    1.0 - (-1.0 / samples).exp()
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Follower {
    /// The smoothed peak level, linear.
    level: f32,
    attack: f32,
    release: f32,
}

impl Follower {
    pub fn set_times(&mut self, attack_ms: f32, release_ms: f32, sample_rate: f32) {
        self.attack = coefficient(attack_ms, sample_rate);
        self.release = coefficient(release_ms, sample_rate);
    }

    /// Takes the loudest of this sample's channels and returns the envelope, 0 to 1.
    #[inline]
    pub fn process(&mut self, peak: f32) -> f32 {
        let x = if peak.is_finite() { peak.abs().min(16.0) } else { 0.0 };
        let a = if x > self.level { self.attack } else { self.release };
        self.level += (x - self.level) * a;
        if self.level < 1e-9 {
            self.level = 0.0;
        }
        self.amount()
    }

    /// The envelope, 0 to 1.
    pub fn amount(&self) -> f32 {
        if self.level <= 0.0 {
            return 0.0;
        }
        ((20.0 * self.level.log10() + RANGE_DB) / RANGE_DB).clamp(0.0, 1.0)
    }

    pub fn reset(&mut self) {
        self.level = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    #[test]
    fn attack_and_release_reach_63_percent_in_their_time() {
        let mut f = Follower::default();
        f.set_times(10.0, 100.0, SR);
        for _ in 0..480 {
            f.process(1.0);
        }
        assert!((f.level - 0.632).abs() < 0.01, "{}", f.level);
        for _ in 0..48_000 {
            f.process(1.0);
        }
        for _ in 0..4_800 {
            f.process(0.0);
        }
        assert!((f.level - 0.368).abs() < 0.01, "{}", f.level);
    }

    #[test]
    fn amount_maps_the_level_in_db() {
        let mut f = Follower::default();
        f.set_times(0.01, 0.01, SR);
        for (peak, want) in [(1.0, 1.0), (0.5f32, 1.0 - 6.02 / 48.0), (0.001, 0.0), (0.0, 0.0), (4.0, 1.0)] {
            for _ in 0..100 {
                f.process(peak);
            }
            assert!((f.amount() - want).abs() < 0.01, "{peak}: {}", f.amount());
        }
    }

    #[test]
    fn ignores_non_finite_input_and_settles_to_zero() {
        let mut f = Follower::default();
        f.set_times(1.0, 1.0, SR);
        f.process(f32::NAN);
        f.process(f32::INFINITY);
        assert!(f.amount().is_finite());
        for _ in 0..100_000 {
            f.process(0.0);
        }
        assert_eq!(f.level, 0.0);
    }
}
