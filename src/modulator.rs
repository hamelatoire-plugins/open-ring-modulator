//! The engine: the carrier and the shifter, the modulation of their frequency, feedback, the
//! dry/wet mix and the output gain.
//!
//! Both effects run all the time and a short crossfade moves between them, so switching the
//! mode never clicks. The dry path is never filtered or delayed, so a mix of 0 is the input
//! untouched and there's no latency (ADR 0003).

use crate::envelope::Follower;
use crate::hilbert::Hilbert;
use crate::oscillator::{waveform_value, Phase, Waveform};
use std::f64::consts::TAU;

pub const MAX_CHANNELS: usize = 2;
/// The carrier's range, in Hz.
pub const MIN_FREQUENCY_HZ: f32 = 0.1;
pub const MAX_FREQUENCY_HZ: f32 = 5_000.0;
/// The coarse shift's range either way, in Hz, and the fine shift's.
pub const MAX_SHIFT_HZ: f32 = 2_000.0;
pub const MAX_FINE_HZ: f32 = 10.0;
/// How far the modulation can move the frequency either way, in octaves.
pub const MAX_MOD_OCTAVES: f32 = 4.0;
pub const MAX_FEEDBACK: f32 = 0.95;
/// The envelope follower's times (ADR 0005).
pub const ENVELOPE_ATTACK_MS: f32 = 5.0;
pub const ENVELOPE_RELEASE_MS: f32 = 150.0;
/// How long switching between ring modulation and frequency shifting crossfades.
pub const MODE_FADE_MS: f32 = 10.0;
/// No frequency goes above this fraction of the sample rate.
const NYQUIST_FRACTION: f32 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Ring,
    Shift,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ModSource {
    #[default]
    Off,
    Lfo,
    Envelope,
}

/// The settings that only change between blocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockSettings {
    pub mode: Mode,
    pub waveform: Waveform,
    /// Ring: the right carrier runs a quarter cycle ahead. Shift: the right channel shifts the
    /// other way.
    pub stereo: bool,
    pub mod_source: ModSource,
    pub lfo_rate_hz: f32,
}

impl Default for BlockSettings {
    fn default() -> Self {
        Self { mode: Mode::Ring, waveform: Waveform::Sine, stereo: false, mod_source: ModSource::Off, lfo_rate_hz: 0.5 }
    }
}

/// The smoothed settings for one sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleSettings {
    pub frequency_hz: f32,
    /// The coarse and fine shift added together, in Hz. Negative shifts down.
    pub shift_hz: f32,
    /// The modulation's depth in octaves. Negative moves the frequency the other way.
    pub mod_octaves: f32,
    pub feedback: f32,
    pub mix: f32,
    pub output_gain: f32,
}

impl Default for SampleSettings {
    fn default() -> Self {
        Self { frequency_hz: 220.0, shift_hz: 50.0, mod_octaves: 1.0, feedback: 0.0, mix: 1.0, output_gain: 1.0 }
    }
}

/// What the editor shows of the last sample.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    /// The carrier's frequency after the modulation, in Hz.
    pub carrier_hz: f32,
    /// The left channel's shift after the modulation, in Hz.
    pub shift_hz: f32,
    /// The modulation's value: -1 to 1 for the LFO, 0 to 1 for the envelope, 0 when off.
    pub modulation: f32,
}

/// A soft limit on the feedback path: unity for small signals, reaching ±1 at ±3,
/// so high feedback can ring but never run away.
#[inline]
fn soft_clip(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

#[derive(Clone, Copy, Debug, Default)]
struct Channel {
    hilbert: Hilbert,
    /// The last wet sample, soft-clipped, fed back into the input.
    feedback: f32,
}

pub struct RingModulator {
    sample_rate: f32,
    block: BlockSettings,
    channels: [Channel; MAX_CHANNELS],
    carrier: Phase,
    shifter: Phase,
    lfo: Phase,
    follower: Follower,
    /// 0 is ring modulation, 1 frequency shifting; between them while crossfading.
    mode_mix: f32,
    mode_step: f32,
}

impl RingModulator {
    pub fn new(sample_rate: f32) -> Self {
        let mut follower = Follower::default();
        follower.set_times(ENVELOPE_ATTACK_MS, ENVELOPE_RELEASE_MS, sample_rate);
        Self {
            sample_rate,
            block: BlockSettings::default(),
            channels: [Channel::default(); MAX_CHANNELS],
            carrier: Phase::default(),
            shifter: Phase::default(),
            lfo: Phase::default(),
            follower,
            mode_mix: 0.0,
            mode_step: 1.0 / (MODE_FADE_MS * 0.001 * sample_rate).max(1.0),
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn set_block(&mut self, settings: &BlockSettings) {
        if self.block.mod_source != settings.mod_source && settings.mod_source == ModSource::Lfo {
            // Start the LFO from its middle, so turning it on doesn't jump.
            self.lfo.reset();
        }
        self.block = *settings;
    }

    /// Jumps straight to the block's mode, as after loading a preset.
    pub fn reset(&mut self) {
        self.channels = [Channel::default(); MAX_CHANNELS];
        self.carrier.reset();
        self.shifter.reset();
        self.lfo.reset();
        self.follower.reset();
        self.mode_mix = self.target_mode_mix();
    }

    fn target_mode_mix(&self) -> f32 {
        match self.block.mode {
            Mode::Ring => 0.0,
            Mode::Shift => 1.0,
        }
    }

    /// The modulation's value for this sample, advancing the LFO and the follower.
    fn next_modulation(&mut self, peak: f32) -> f32 {
        let envelope = self.follower.process(peak);
        let lfo_phase = self.lfo.advance(self.block.lfo_rate_hz as f64 / self.sample_rate as f64);
        match self.block.mod_source {
            ModSource::Off => 0.0,
            ModSource::Lfo => (TAU * lfo_phase).sin() as f32,
            ModSource::Envelope => envelope,
        }
    }

    /// Processes one sample of every channel. `input` and `output` have one entry per channel,
    /// up to [`MAX_CHANNELS`].
    pub fn process(&mut self, s: &SampleSettings, input: &[f32], output: &mut [f32]) -> Frame {
        let channels = input.len().min(output.len()).min(MAX_CHANNELS);
        let mut clean = [0.0f32; MAX_CHANNELS];
        let mut peak = 0.0f32;
        for c in 0..channels {
            clean[c] = if input[c].is_finite() { input[c] } else { 0.0 };
            peak = peak.max(clean[c].abs());
        }

        let modulation = self.next_modulation(peak);
        let factor = (s.mod_octaves.clamp(-MAX_MOD_OCTAVES, MAX_MOD_OCTAVES) * modulation).exp2();
        let limit = NYQUIST_FRACTION * self.sample_rate;
        let carrier_hz = (s.frequency_hz * factor).clamp(0.0, limit);
        let shift_hz = (s.shift_hz * factor).clamp(-limit, limit);
        let carrier_dt = carrier_hz as f64 / self.sample_rate as f64;
        let carrier_phase = self.carrier.advance(carrier_dt);
        let shift_phase = self.shifter.advance(shift_hz as f64 / self.sample_rate as f64);

        let target = self.target_mode_mix();
        if self.mode_mix < target {
            self.mode_mix = (self.mode_mix + self.mode_step).min(target);
        } else if self.mode_mix > target {
            self.mode_mix = (self.mode_mix - self.mode_step).max(target);
        }
        let mode_mix = self.mode_mix;

        let feedback = s.feedback.clamp(0.0, MAX_FEEDBACK);
        let mix = s.mix.clamp(0.0, 1.0);
        let stereo = self.block.stereo && channels > 1;
        for c in 0..channels {
            let right = stereo && c == 1;
            let channel = &mut self.channels[c];
            let x = clean[c] + feedback * channel.feedback;

            // The Hilbert filter runs in both modes, so the shifter is ready when it fades in.
            let (i, q) = channel.hilbert.process(x);
            let ring = if mode_mix < 1.0 {
                let phase = if right { carrier_phase + 0.25 } else { carrier_phase };
                x * waveform_value(self.block.waveform, phase, carrier_dt)
            } else {
                0.0
            };
            let shift = if mode_mix > 0.0 {
                let theta = TAU * if right { -shift_phase } else { shift_phase };
                (i as f64 * theta.cos() + q as f64 * theta.sin()) as f32
            } else {
                0.0
            };
            let wet = ring + (shift - ring) * mode_mix;

            channel.feedback = soft_clip(wet);
            if channel.feedback.abs() < 1e-20 {
                channel.feedback = 0.0;
            }
            output[c] = (clean[c] * (1.0 - mix) + wet * mix) * s.output_gain;
        }

        Frame { carrier_hz, shift_hz, modulation }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn sine(hz: f32, len: usize) -> Vec<f32> {
        (0..len).map(|k| (TAU * hz as f64 * k as f64 / SR as f64).sin() as f32 * 0.5).collect()
    }

    /// The amplitude of the component at `hz` in `signal`, by a Hann-windowed Goertzel.
    fn level_at(signal: &[f32], hz: f32) -> f32 {
        let n = signal.len();
        let w = TAU * hz as f64 / SR as f64;
        let (mut re, mut im, mut norm) = (0.0f64, 0.0f64, 0.0f64);
        for (k, &x) in signal.iter().enumerate() {
            let window = 0.5 - 0.5 * (TAU * k as f64 / n as f64).cos();
            re += x as f64 * window * (w * k as f64).cos();
            im -= x as f64 * window * (w * k as f64).sin();
            norm += window;
        }
        (2.0 * (re * re + im * im).sqrt() / norm) as f32
    }

    fn db(x: f32) -> f32 {
        20.0 * x.max(1e-12).log10()
    }

    fn engine(block: BlockSettings) -> RingModulator {
        let mut m = RingModulator::new(SR);
        m.set_block(&block);
        m.reset();
        m
    }

    /// Runs a stereo (or mono) signal through and returns both outputs, skipping nothing.
    fn run(m: &mut RingModulator, s: &SampleSettings, left: &[f32], right: Option<&[f32]>) -> (Vec<f32>, Vec<f32>, Vec<Frame>) {
        let (mut l, mut r, mut frames) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..left.len() {
            let mut out = [0.0; 2];
            if let Some(right) = right {
                frames.push(m.process(s, &[left[k], right[k]], &mut out));
                r.push(out[1]);
            } else {
                frames.push(m.process(s, &[left[k]], &mut out[..1]));
            }
            l.push(out[0]);
        }
        (l, r, frames)
    }

    fn settle(signal: &[f32]) -> &[f32] {
        &signal[signal.len() / 4..]
    }

    #[test]
    fn mix_zero_is_bit_transparent() {
        let input = sine(330.0, 4_000);
        for mode in [Mode::Ring, Mode::Shift] {
            let mut m = engine(BlockSettings { mode, mod_source: ModSource::Lfo, ..Default::default() });
            let s = SampleSettings { mix: 0.0, feedback: 0.5, ..Default::default() };
            let (l, r, _) = run(&mut m, &s, &input, Some(&input));
            assert_eq!(l, input);
            assert_eq!(r, input);
        }
    }

    #[test]
    fn ring_modulation_leaves_only_the_sum_and_difference() {
        let input = sine(1_000.0, 48_000);
        let mut m = engine(BlockSettings::default());
        let s = SampleSettings { frequency_hz: 300.0, ..Default::default() };
        let (l, _, _) = run(&mut m, &s, &input, None);
        let out = settle(&l);
        // 0.5 × sin · sin = 0.25 at each sideband.
        assert!((level_at(out, 1_300.0) - 0.25).abs() < 0.01, "{}", level_at(out, 1_300.0));
        assert!((level_at(out, 700.0) - 0.25).abs() < 0.01, "{}", level_at(out, 700.0));
        assert!(db(level_at(out, 1_000.0)) < -80.0, "{}", db(level_at(out, 1_000.0)));
        assert!(db(level_at(out, 300.0)) < -80.0);
    }

    #[test]
    fn a_square_carrier_adds_odd_harmonic_sidebands() {
        let input = sine(1_000.0, 48_000);
        let mut m = engine(BlockSettings { waveform: Waveform::Square, ..Default::default() });
        let s = SampleSettings { frequency_hz: 200.0, ..Default::default() };
        let (l, _, _) = run(&mut m, &s, &input, None);
        let out = settle(&l);
        // The square's third harmonic, 600 Hz, gives sidebands at 400 and 1600 Hz.
        assert!(db(level_at(out, 1_600.0)) > -30.0, "{}", db(level_at(out, 1_600.0)));
        assert!(db(level_at(out, 1_400.0)) < -60.0, "{}", db(level_at(out, 1_400.0)));
    }

    #[test]
    fn shifting_moves_every_frequency_by_the_same_hz() {
        for (hz, shift) in [(1_000.0, 100.0), (1_000.0, -100.0), (200.0, 37.5), (5_000.0, -1_500.0), (440.0, 2_000.0)] {
            let input = sine(hz, 48_000);
            let mut m = engine(BlockSettings { mode: Mode::Shift, ..Default::default() });
            let s = SampleSettings { shift_hz: shift, ..Default::default() };
            let (l, _, _) = run(&mut m, &s, &input, None);
            let out = settle(&l);
            let wanted = level_at(out, hz + shift);
            let image = level_at(out, (hz - shift).abs());
            assert!((wanted - 0.5).abs() < 0.02, "{hz}+{shift}: {wanted}");
            assert!(db(wanted) - db(image) > 35.0, "{hz}+{shift}: image only {} dB down", db(wanted) - db(image));
            assert!(db(level_at(out, hz)) < -40.0, "{hz}+{shift}: input left");
        }
    }

    #[test]
    fn stereo_shifts_the_right_channel_the_other_way() {
        let input = sine(1_000.0, 48_000);
        let mut m = engine(BlockSettings { mode: Mode::Shift, stereo: true, ..Default::default() });
        let s = SampleSettings { shift_hz: 150.0, ..Default::default() };
        let (l, r, _) = run(&mut m, &s, &input, Some(&input));
        assert!(db(level_at(settle(&l), 1_150.0)) > -7.0);
        assert!(db(level_at(settle(&r), 850.0)) > -7.0);
        assert!(db(level_at(settle(&r), 1_150.0)) < -35.0);
    }

    #[test]
    fn stereo_ring_runs_the_right_carrier_a_quarter_cycle_ahead() {
        let dc = vec![0.5; 4_800];
        let mut m = engine(BlockSettings { stereo: true, ..Default::default() });
        let s = SampleSettings { frequency_hz: 100.0, ..Default::default() };
        let (l, r, _) = run(&mut m, &s, &dc, Some(&dc));
        // A DC input shows the carrier itself: sine on the left, cosine on the right.
        assert!(l[0].abs() < 1e-6);
        assert!((r[0] - 0.5).abs() < 1e-6);
        assert!((l[120] - 0.5).abs() < 1e-3, "{}", l[120]);
    }

    #[test]
    fn zero_shift_keeps_the_level() {
        let input = sine(2_000.0, 48_000);
        let mut m = engine(BlockSettings { mode: Mode::Shift, ..Default::default() });
        let s = SampleSettings { shift_hz: 0.0, ..Default::default() };
        let (l, _, _) = run(&mut m, &s, &input, None);
        assert!((level_at(settle(&l), 2_000.0) - 0.5).abs() < 0.01);
    }

    #[test]
    fn the_lfo_sweeps_the_carrier_by_its_depth_in_octaves() {
        let silence = vec![0.0; 48_000];
        let mut m = engine(BlockSettings { mod_source: ModSource::Lfo, lfo_rate_hz: 2.0, ..Default::default() });
        let s = SampleSettings { frequency_hz: 400.0, mod_octaves: 1.0, ..Default::default() };
        let (_, _, frames) = run(&mut m, &s, &silence, None);
        let lo = frames.iter().map(|f| f.carrier_hz).fold(f32::MAX, f32::min);
        let hi = frames.iter().map(|f| f.carrier_hz).fold(0.0, f32::max);
        assert!((lo - 200.0).abs() < 0.5 && (hi - 800.0).abs() < 0.5, "{lo} {hi}");
        assert_eq!(frames[0].carrier_hz, 400.0);
        // The shift follows the same way.
        let mut m = engine(BlockSettings { mode: Mode::Shift, mod_source: ModSource::Lfo, lfo_rate_hz: 2.0, ..Default::default() });
        let s = SampleSettings { shift_hz: -100.0, mod_octaves: 2.0, ..Default::default() };
        let (_, _, frames) = run(&mut m, &s, &silence, None);
        let most = frames.iter().map(|f| f.shift_hz).fold(0.0, f32::min);
        assert!((most + 400.0).abs() < 1.0, "{most}");
    }

    #[test]
    fn the_envelope_raises_the_carrier_with_the_level() {
        let mut signal = vec![0.0; 24_000];
        signal.extend(sine(500.0, 24_000).iter().map(|x| x * 2.0));
        let mut m = engine(BlockSettings { mod_source: ModSource::Envelope, ..Default::default() });
        let s = SampleSettings { frequency_hz: 100.0, mod_octaves: 2.0, ..Default::default() };
        let (_, _, frames) = run(&mut m, &s, &signal, None);
        assert_eq!(frames[20_000].carrier_hz, 100.0);
        assert!(frames[47_000].carrier_hz > 350.0, "{}", frames[47_000].carrier_hz);
        // A negative depth moves it down instead.
        let mut m = engine(BlockSettings { mod_source: ModSource::Envelope, ..Default::default() });
        let s = SampleSettings { frequency_hz: 100.0, mod_octaves: -2.0, ..Default::default() };
        let (_, _, frames) = run(&mut m, &s, &signal, None);
        assert!(frames[47_000].carrier_hz < 30.0, "{}", frames[47_000].carrier_hz);
    }

    #[test]
    fn frequencies_never_pass_nyquist() {
        let mut m = engine(BlockSettings { mod_source: ModSource::Envelope, ..Default::default() });
        let s = SampleSettings { frequency_hz: MAX_FREQUENCY_HZ, shift_hz: MAX_SHIFT_HZ, mod_octaves: 4.0, ..Default::default() };
        let (_, _, frames) = run(&mut m, &s, &vec![1.0; 4_800], None);
        let last = frames.last().unwrap();
        assert!(last.carrier_hz <= SR * 0.45 && last.shift_hz <= SR * 0.45);
    }

    #[test]
    fn stable_at_max_feedback() {
        for mode in [Mode::Ring, Mode::Shift] {
            let mut m = engine(BlockSettings { mode, waveform: Waveform::Square, ..Default::default() });
            let s = SampleSettings { frequency_hz: 1.0, shift_hz: 0.5, feedback: MAX_FEEDBACK, ..Default::default() };
            let mut input = vec![1.0; 48_000];
            input.extend(vec![0.0; 96_000]);
            let (l, _, _) = run(&mut m, &s, &input, None);
            assert!(l.iter().all(|x| x.is_finite() && x.abs() < 20.0), "{mode:?}");
            let tail = &l[l.len() - 4_800..];
            assert!(tail.iter().all(|x| x.abs() < 1e-3), "{mode:?} still ringing at {}", tail.iter().fold(0.0f32, |a, x| a.max(x.abs())));
        }
    }

    #[test]
    fn no_nans_or_denormals_at_extreme_settings() {
        let mut input = vec![f32::NAN, f32::INFINITY, -f32::INFINITY, 1e30, -1e30];
        input.extend(vec![0.0; 200_000]);
        for mode in [Mode::Ring, Mode::Shift] {
            let mut m = engine(BlockSettings { mode, mod_source: ModSource::Envelope, ..Default::default() });
            let s = SampleSettings { feedback: MAX_FEEDBACK, mod_octaves: 4.0, ..Default::default() };
            let (l, _, _) = run(&mut m, &s, &input, None);
            assert!(l.iter().all(|x| x.is_finite() && (*x == 0.0 || x.is_normal())), "{mode:?}");
        }
    }

    #[test]
    fn switching_the_mode_crossfades() {
        let input = sine(200.0, 9_600);
        let mut m = engine(BlockSettings::default());
        let s = SampleSettings { frequency_hz: 1.0, shift_hz: 1.0, ..Default::default() };
        let mut out = Vec::new();
        for (k, &x) in input.iter().enumerate() {
            if k == 4_800 {
                m.set_block(&BlockSettings { mode: Mode::Shift, ..Default::default() });
            }
            let mut o = [0.0];
            m.process(&s, &[x], &mut o);
            out.push(o[0]);
        }
        let biggest_step = out[4_700..5_400].windows(2).fold(0.0f32, |a, w| a.max((w[1] - w[0]).abs()));
        // A 200 Hz sine at 0.5 moves at most 0.013 per sample.
        assert!(biggest_step < 0.03, "{biggest_step}");
    }

    #[test]
    fn mono_works() {
        let input = sine(1_000.0, 24_000);
        let mut m = engine(BlockSettings { mode: Mode::Shift, stereo: true, ..Default::default() });
        let s = SampleSettings { shift_hz: 100.0, ..Default::default() };
        let (l, _, _) = run(&mut m, &s, &input, None);
        assert!(db(level_at(settle(&l), 1_100.0)) > -7.0);
    }

    #[test]
    fn processing_never_allocates() {
        let mut m = RingModulator::new(96_000.0);
        nice_assert_no_alloc::assert_no_alloc(|| {
            for i in 0..20_000 {
                if i % 512 == 0 {
                    let block = BlockSettings {
                        mode: if (i / 512) % 2 == 0 { Mode::Ring } else { Mode::Shift },
                        waveform: Waveform::Saw,
                        stereo: true,
                        mod_source: if (i / 1024) % 2 == 0 { ModSource::Lfo } else { ModSource::Envelope },
                        lfo_rate_hz: 3.0,
                    };
                    m.set_block(&block);
                }
                let s = SampleSettings { feedback: 0.6, mix: 0.7, ..Default::default() };
                let x = (i as f32 * 0.01).sin();
                m.process(&s, &[x, x], &mut [0.0; 2]);
            }
        });
    }
}
