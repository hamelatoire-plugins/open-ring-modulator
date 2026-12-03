use nice_plug::prelude::*;
use nice_plug_egui::EguiEditorState;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

mod editor;
pub mod envelope;
pub mod hilbert;
pub mod modulator;
pub mod oscillator;
pub mod presets;
pub mod user_presets;

use modulator::{
    BlockSettings, ModSource, Mode, RingModulator, SampleSettings, MAX_CHANNELS, MAX_FEEDBACK, MAX_FINE_HZ,
    MAX_FREQUENCY_HZ, MAX_MOD_OCTAVES, MAX_SHIFT_HZ, MIN_FREQUENCY_HZ,
};
use oscillator::Waveform;

/// How many of the latest input and output samples the editor can read for its spectrum.
pub const SCOPE_LEN: usize = 8192;

/// The latest samples of a mono signal, written by the audio thread and read by the editor
/// without locks. A frame may mix samples from two blocks; for a spectrum display that's fine.
pub struct SampleRing {
    samples: Box<[AtomicF32]>,
    /// Where the next sample goes.
    write: AtomicUsize,
}

impl Default for SampleRing {
    fn default() -> Self {
        Self { samples: (0..SCOPE_LEN).map(|_| AtomicF32::new(0.0)).collect(), write: AtomicUsize::new(0) }
    }
}

impl SampleRing {
    /// Writes a block of samples. Doesn't allocate.
    pub fn push(&self, samples: &[f32]) {
        let mut w = self.write.load(Ordering::Relaxed);
        for &x in samples {
            self.samples[w].store(x, Ordering::Relaxed);
            w = (w + 1) % SCOPE_LEN;
        }
        self.write.store(w, Ordering::Release);
    }

    /// Copies the latest `out.len()` samples, oldest first.
    pub fn read(&self, out: &mut [f32]) {
        let n = out.len().min(SCOPE_LEN);
        let end = self.write.load(Ordering::Acquire);
        let start = (end + SCOPE_LEN - n) % SCOPE_LEN;
        for (k, o) in out[..n].iter_mut().enumerate() {
            *o = self.samples[(start + k) % SCOPE_LEN].load(Ordering::Relaxed);
        }
    }
}

/// What the audio thread hands to the editor.
pub struct Shared {
    /// The input and output, summed to mono.
    pub input: SampleRing,
    pub output: SampleRing,
    /// The carrier and the shift after the modulation, and the modulation's value, at the
    /// end of the last block.
    pub carrier_hz: AtomicF32,
    pub shift_hz: AtomicF32,
    pub modulation: AtomicF32,
    pub sample_rate: AtomicF32,
    pub channels: AtomicUsize,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            input: SampleRing::default(),
            output: SampleRing::default(),
            carrier_hz: AtomicF32::new(220.0),
            shift_hz: AtomicF32::new(50.0),
            modulation: AtomicF32::new(0.0),
            sample_rate: AtomicF32::new(48_000.0),
            channels: AtomicUsize::new(2),
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeParam {
    #[id = "ring"]
    #[name = "Ring modulator"]
    Ring,
    #[id = "shift"]
    #[name = "Frequency shifter"]
    Shift,
}

impl ModeParam {
    pub fn mode(self) -> Mode {
        match self {
            Self::Ring => Mode::Ring,
            Self::Shift => Mode::Shift,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveformParam {
    #[id = "sine"]
    #[name = "Sine"]
    Sine,
    #[id = "triangle"]
    #[name = "Triangle"]
    Triangle,
    #[id = "square"]
    #[name = "Square"]
    Square,
    #[id = "saw"]
    #[name = "Saw"]
    Saw,
}

impl WaveformParam {
    pub fn waveform(self) -> Waveform {
        match self {
            Self::Sine => Waveform::Sine,
            Self::Triangle => Waveform::Triangle,
            Self::Square => Waveform::Square,
            Self::Saw => Waveform::Saw,
        }
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModSourceParam {
    #[id = "off"]
    #[name = "Off"]
    Off,
    #[id = "lfo"]
    #[name = "LFO"]
    Lfo,
    #[id = "envelope"]
    #[name = "Envelope"]
    Envelope,
}

impl ModSourceParam {
    pub fn source(self) -> ModSource {
        match self {
            Self::Off => ModSource::Off,
            Self::Lfo => ModSource::Lfo,
            Self::Envelope => ModSource::Envelope,
        }
    }
}

#[derive(Params)]
pub struct RingModParams {
    /// Whether the editor shows every control or only the main ones (ADR 0013). Saved with
    /// the session but not a parameter: it changes nothing in the sound.
    #[persist = "advanced_view"]
    pub advanced_view: Arc<AtomicBool>,
    #[id = "mode"]
    pub mode: EnumParam<ModeParam>,
    /// The ring modulator's carrier frequency.
    #[id = "frequency"]
    pub frequency: FloatParam,
    #[id = "waveform"]
    pub waveform: EnumParam<WaveformParam>,
    /// The frequency shifter's coarse shift, in Hz.
    #[id = "shift"]
    pub shift: FloatParam,
    /// Added to the coarse shift, in Hz.
    #[id = "fine"]
    pub fine: FloatParam,
    /// Ring: the right carrier a quarter cycle ahead. Shift: the right channel shifted the
    /// other way.
    #[id = "stereo"]
    pub stereo: BoolParam,
    #[id = "mod_source"]
    pub mod_source: EnumParam<ModSourceParam>,
    /// How far the modulation moves the frequency, in octaves.
    #[id = "mod_depth"]
    pub mod_depth: FloatParam,
    #[id = "lfo_rate"]
    pub lfo_rate: FloatParam,
    #[id = "feedback"]
    pub feedback: FloatParam,
    #[id = "mix"]
    pub mix: FloatParam,
    #[id = "output"]
    pub output: FloatParam,
    /// The user preset last loaded or saved from the menu, by name, or empty (ADR 0015). Saved
    /// with the session but not a parameter: it changes nothing in the sound.
    #[persist = "user-preset"]
    pub user_preset: Arc<RwLock<String>>,
}

pub fn hz_to_string(v: f32) -> String {
    let a = v.abs();
    if a >= 1000.0 {
        format!("{:.2} kHz", v / 1000.0)
    } else if a >= 100.0 {
        format!("{v:.0} Hz")
    } else if a >= 10.0 {
        format!("{v:.1} Hz")
    } else {
        format!("{v:.2} Hz")
    }
}

fn string_to_hz(text: &str) -> Option<f32> {
    let t = text.trim().to_lowercase();
    if let Some(k) = t.strip_suffix("khz").or_else(|| t.strip_suffix('k')) {
        return k.trim().parse::<f32>().ok().map(|v| v * 1000.0);
    }
    t.trim_end_matches("hz").trim().parse().ok()
}

/// A shift with its sign, so up and down read clearly.
pub fn shift_to_string(v: f32) -> String {
    if v.abs() < 0.005 {
        "0 Hz".to_owned()
    } else if v > 0.0 {
        format!("+{}", hz_to_string(v))
    } else {
        hz_to_string(v)
    }
}

fn string_to_shift(text: &str) -> Option<f32> {
    string_to_hz(text.trim().trim_start_matches('+'))
}

fn percent(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

impl RingModParams {
    /// The names of the controls only the advanced view shows that are away from their
    /// defaults, so the simple view can say that something it hides is shaping the sound.
    /// The modulation's depth and rate only count through its source: with it off they do
    /// nothing.
    pub fn hidden_changes(&self) -> Vec<&'static str> {
        fn changed<P: Param>(param: &P) -> bool {
            param.unmodulated_normalized_value() != param.default_normalized_value()
        }
        [
            ("Fine", changed(&self.fine)),
            ("Stereo", changed(&self.stereo)),
            ("Modulation", changed(&self.mod_source)),
            ("Feedback", changed(&self.feedback)),
        ]
        .into_iter()
        .filter_map(|(name, changed)| changed.then_some(name))
        .collect()
    }
}

impl Default for RingModParams {
    fn default() -> Self {
        Self {
            advanced_view: Arc::new(AtomicBool::new(false)),
            mode: EnumParam::new("Mode", ModeParam::Ring),
            frequency: FloatParam::new(
                "Frequency",
                220.0,
                FloatRange::Skewed { min: MIN_FREQUENCY_HZ, max: MAX_FREQUENCY_HZ, factor: FloatRange::skew_factor(-2.5) },
            )
            .with_smoother(SmoothingStyle::Logarithmic(30.0))
            .with_value_to_string(Arc::new(hz_to_string))
            .with_string_to_value(Arc::new(string_to_hz)),
            waveform: EnumParam::new("Waveform", WaveformParam::Sine),
            shift: FloatParam::new(
                "Shift",
                50.0,
                FloatRange::SymmetricalSkewed {
                    min: -MAX_SHIFT_HZ,
                    max: MAX_SHIFT_HZ,
                    factor: FloatRange::skew_factor(-2.0),
                    center: 0.0,
                },
            )
            .with_smoother(SmoothingStyle::Linear(30.0))
            .with_value_to_string(Arc::new(shift_to_string))
            .with_string_to_value(Arc::new(string_to_shift)),
            fine: FloatParam::new("Fine", 0.0, FloatRange::Linear { min: -MAX_FINE_HZ, max: MAX_FINE_HZ })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_step_size(0.01)
                .with_value_to_string(Arc::new(shift_to_string))
                .with_string_to_value(Arc::new(string_to_shift)),
            stereo: BoolParam::new("Stereo", false),
            mod_source: EnumParam::new("Mod source", ModSourceParam::Off),
            mod_depth: FloatParam::new("Mod depth", 1.0, FloatRange::Linear { min: -MAX_MOD_OCTAVES, max: MAX_MOD_OCTAVES })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_step_size(0.01)
                .with_unit(" oct"),
            lfo_rate: FloatParam::new("LFO rate", 0.5, FloatRange::Skewed { min: 0.02, max: 20.0, factor: FloatRange::skew_factor(-2.0) })
                .with_unit(" Hz")
                .with_value_to_string(Arc::new(|v| if v < 1.0 { format!("{v:.3}") } else { format!("{v:.2}") })),
            feedback: percent("Feedback", 0.0, 0.0, MAX_FEEDBACK),
            mix: percent("Mix", 1.0, 0.0, 1.0),
            output: FloatParam::new("Output", 0.0, FloatRange::Linear { min: -24.0, max: 12.0 })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_step_size(0.1)
                .with_unit(" dB"),
            user_preset: Arc::new(RwLock::new(String::new())),
        }
    }
}

impl RingModParams {
    pub fn block_settings(&self) -> BlockSettings {
        BlockSettings {
            mode: self.mode.value().mode(),
            waveform: self.waveform.value().waveform(),
            stereo: self.stereo.value(),
            mod_source: self.mod_source.value().source(),
            lfo_rate_hz: self.lfo_rate.value(),
        }
    }

    /// The smoothed settings for the next sample, advancing every smoother by one.
    fn next_sample_settings(&self) -> SampleSettings {
        SampleSettings {
            frequency_hz: self.frequency.smoothed.next(),
            shift_hz: self.shift.smoothed.next() + self.fine.smoothed.next(),
            mod_octaves: self.mod_depth.smoothed.next(),
            feedback: self.feedback.smoothed.next(),
            mix: self.mix.smoothed.next(),
            output_gain: util::db_to_gain(self.output.smoothed.next()),
        }
    }
}

pub struct OpenRingModulator {
    params: Arc<RingModParams>,
    editor_state: Arc<EguiEditorState>,
    shared: Arc<Shared>,
    /// Created in `activate()`, once the sample rate is known.
    engine: Option<RingModulator>,
    /// One block's mono input and output for the editor, sized in `activate()`.
    scope_in: Vec<f32>,
    scope_out: Vec<f32>,
}

impl Default for OpenRingModulator {
    fn default() -> Self {
        Self {
            params: Arc::new(RingModParams::default()),
            editor_state: editor::default_state(),
            shared: Arc::new(Shared::default()),
            engine: None,
            scope_in: Vec::new(),
            scope_out: Vec::new(),
        }
    }
}

const fn layout(channels: u32) -> AudioIOLayout {
    AudioIOLayout {
        main_input_channels: NonZeroU32::new(channels),
        main_output_channels: NonZeroU32::new(channels),
        names: PortNames { layout: None, main_input: Some("Input"), main_output: Some("Output"), aux_inputs: &[], aux_outputs: &[] },
        ..AudioIOLayout::const_default()
    }
}

impl Plugin for OpenRingModulator {
    const NAME: &'static str = "Open Ring Modulator";
    const VENDOR: &'static str = "hamelatoire";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[layout(2), layout(1)];

    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = editor::Editor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.editor_state.clone(), self.params.clone(), self.shared.clone())
    }

    fn activate(
        &mut self,
        audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        // The Hilbert filter is an IIR all-pass network with no lookahead, so there's no
        // latency to report (ADR 0003).
        context.set_latency_samples(0);
        let mut engine = RingModulator::new(buffer_config.sample_rate);
        engine.set_block(&self.params.block_settings());
        engine.reset();
        self.engine = Some(engine);
        let max_block = buffer_config.max_buffer_size as usize;
        self.scope_in = vec![0.0; max_block];
        self.scope_out = vec![0.0; max_block];
        self.shared.sample_rate.store(buffer_config.sample_rate, Ordering::Relaxed);
        let channels = audio_io_layout.main_output_channels.map_or(2, |c| c.get() as usize);
        self.shared.channels.store(channels.min(MAX_CHANNELS), Ordering::Relaxed);
        true
    }

    fn reset(&mut self) {
        if let Some(engine) = self.engine.as_mut() {
            engine.set_block(&self.params.block_settings());
            engine.reset();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(engine) = self.engine.as_mut() else {
            return ProcessStatus::Normal;
        };
        let params = &*self.params;
        let shared = &*self.shared;
        engine.set_block(&params.block_settings());

        let mut input = [0.0; MAX_CHANNELS];
        let mut output = [0.0; MAX_CHANNELS];
        let mut frame = None;
        let mut n = 0;
        for mut samples in buffer.iter_samples() {
            let settings = params.next_sample_settings();
            let channels = samples.len().min(MAX_CHANNELS);
            for (c, x) in input.iter_mut().enumerate().take(channels) {
                *x = samples.get_mut(c).copied().unwrap_or(0.0);
            }
            frame = Some(engine.process(&settings, &input[..channels], &mut output[..channels]));
            for (c, &y) in output.iter().enumerate().take(channels) {
                if let Some(sample) = samples.get_mut(c) {
                    *sample = y;
                }
            }
            if n < self.scope_in.len() {
                let scale = 1.0 / channels.max(1) as f32;
                self.scope_in[n] = input[..channels].iter().sum::<f32>() * scale;
                self.scope_out[n] = output[..channels].iter().sum::<f32>() * scale;
                n += 1;
            }
        }

        shared.input.push(&self.scope_in[..n]);
        shared.output.push(&self.scope_out[..n]);
        if let Some(frame) = frame {
            shared.carrier_hz.store(frame.carrier_hz, Ordering::Relaxed);
            shared.shift_hz.store(frame.shift_hz, Ordering::Relaxed);
            shared.modulation.store(frame.modulation, Ordering::Relaxed);
        }
        ProcessStatus::Normal
    }
}

impl ClapPlugin for OpenRingModulator {
    const CLAP_ID: &'static str = "com.hamelatoire.ring-modulator";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("A ring modulator and frequency shifter with a carrier oscillator, LFO and envelope modulation, and feedback");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::FrequencyShifter,
        ClapFeature::Mono,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for OpenRingModulator {
    const VST3_CLASS_ID: [u8; 16] = *b"HamelatoireRmfs_";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Fx, Vst3SubCategory::Modulation];
}

nice_export_clap!(OpenRingModulator);
nice_export_vst3!(OpenRingModulator);

#[cfg(test)]
mod tests {
    use super::*;
    use presets::{current, Preset, PRESETS};

    #[test]
    fn hz_text_round_trips() {
        assert_eq!(hz_to_string(800.0), "800 Hz");
        assert_eq!(hz_to_string(45.0), "45.0 Hz");
        assert_eq!(hz_to_string(1500.0), "1.50 kHz");
        assert_eq!(string_to_hz("2k"), Some(2000.0));
        assert_eq!(string_to_hz("150 Hz"), Some(150.0));
    }

    #[test]
    fn shift_text_shows_the_direction() {
        assert_eq!(shift_to_string(50.0), "+50.0 Hz");
        assert_eq!(shift_to_string(-250.0), "-250 Hz");
        assert_eq!(shift_to_string(0.0), "0 Hz");
        assert_eq!(string_to_shift("+12.5 Hz"), Some(12.5));
        assert_eq!(string_to_shift("-1k"), Some(-1000.0));
    }

    #[test]
    fn defaults() {
        let params = RingModParams::default();
        let block = params.block_settings();
        assert_eq!(block.mode, Mode::Ring);
        assert_eq!(block.mod_source, ModSource::Off);
        assert_eq!(params.frequency.value(), 220.0);
        assert_eq!(params.shift.value(), 50.0);
        assert_eq!(params.feedback.value(), 0.0);
        assert_eq!(params.mix.value(), 1.0);
    }

    #[test]
    fn every_enum_maps() {
        assert_eq!(WaveformParam::Saw.waveform(), Waveform::Saw);
        assert_eq!(ModSourceParam::Envelope.source(), ModSource::Envelope);
        assert_eq!(ModeParam::Shift.mode(), Mode::Shift);
    }

    #[test]
    fn the_sample_ring_returns_the_latest_samples_in_order() {
        let ring = SampleRing::default();
        let block: Vec<f32> = (0..SCOPE_LEN + 100).map(|k| k as f32).collect();
        ring.push(&block[..50]);
        ring.push(&block[50..]);
        let mut out = [0.0; 4];
        ring.read(&mut out);
        let last = (SCOPE_LEN + 99) as f32;
        assert_eq!(out, [last - 3.0, last - 2.0, last - 1.0, last]);
    }

    #[test]
    fn pushing_to_the_ring_never_allocates() {
        let ring = SampleRing::default();
        let block = [0.5; 512];
        nice_assert_no_alloc::assert_no_alloc(|| {
            for _ in 0..100 {
                ring.push(&block);
            }
        });
    }

    /// Sets a parameter the way a host does.
    fn set_plain<P: Param>(param: &P, value: P::Plain) {
        // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
        unsafe { param.as_ptr()._internal_set_normalized_value(param.preview_normalized(value)) };
    }

    /// Sets every parameter a preset sets, the way applying it through the host does.
    fn load(params: &RingModParams, preset: &Preset) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = preset.target(&id, ptr) {
                    ptr._internal_set_normalized_value(t);
                }
            }
        }
    }

    #[test]
    fn simple_view_flags_hidden_controls_that_shape_the_sound() {
        let params = RingModParams::default();
        assert!(params.hidden_changes().is_empty());
        // The depth and rate mean nothing while the modulation is off.
        set_plain(&params.mod_depth, 3.0);
        set_plain(&params.lfo_rate, 4.0);
        assert!(params.hidden_changes().is_empty());
        set_plain(&params.mod_source, ModSourceParam::Lfo);
        set_plain(&params.feedback, 0.3);
        assert_eq!(params.hidden_changes(), ["Modulation", "Feedback"]);
        // Controls the simple view shows don't count.
        set_plain(&params.frequency, 1_000.0);
        set_plain(&params.mix, 0.5);
        assert_eq!(params.hidden_changes().len(), 2);
    }

    #[test]
    fn the_view_is_saved_with_the_session() {
        let params = RingModParams::default();
        params.advanced_view.store(true, Ordering::Relaxed);
        let saved = params.serialize_fields();
        let loaded = RingModParams::default();
        assert!(!loaded.advanced_view.load(Ordering::Relaxed));
        loaded.deserialize_fields(&saved);
        assert!(loaded.advanced_view.load(Ordering::Relaxed));
    }

    #[test]
    fn presets_name_real_parameters_in_range() {
        let params = RingModParams::default();
        let map = params.param_map();
        let names: Vec<_> = PRESETS.iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            [
                "Bell Tones", "Robot Voice", "Choppy Tremolo", "Clanging Metal", "Drifting Sidebands", "Envelope Growl",
                "Wide Detune", "Endless Rise", "Endless Fall", "Off-Key Shimmer", "Seasick Drop",
            ]
        );
        for preset in &PRESETS {
            for &(id, plain) in preset.values {
                assert!(!presets::KEPT.contains(&id), "{}: sets the global {id}", preset.name);
                let (_, ptr, _) = map.iter().find(|(i, _, _)| i == id).unwrap_or_else(|| panic!("{}: no parameter {id}", preset.name));
                let back = unsafe { ptr.preview_plain(ptr.preview_normalized(plain)) };
                assert!((back - plain).abs() <= plain.abs() * 1e-3 + 1e-3, "{}: {id} = {plain} comes back as {back}", preset.name);
            }
        }
        // Both modes are covered.
        for mode in [0.0, 1.0] {
            assert!(PRESETS.iter().any(|p| p.values.contains(&("mode", mode))));
        }
    }

    #[test]
    fn applying_a_preset_sets_its_parameters() {
        let params = RingModParams::default();
        set_plain(&params.mix, 0.4);
        set_plain(&params.output, -6.0);
        set_plain(&params.waveform, WaveformParam::Saw);
        load(&params, &PRESETS[7]); // Endless Rise
        assert_eq!(params.mode.value(), ModeParam::Shift);
        assert!((params.shift.value() - 7.0).abs() < 1e-2);
        assert!((params.feedback.value() - 0.75).abs() < 1e-4);
        // What the preset leaves out goes back to its default.
        assert_eq!(params.waveform.value(), WaveformParam::Sine);
        assert_eq!(params.mod_source.value(), ModSourceParam::Off);
        // The globals stay where they were.
        assert!((params.mix.value() - 0.4).abs() < 1e-4);
        assert!((params.output.value() + 6.0).abs() < 1e-3);
    }

    #[test]
    fn an_applied_preset_is_recognised_until_a_knob_moves() {
        let params = RingModParams::default();
        assert!(current(&params).is_none());
        for preset in &PRESETS {
            load(&params, preset);
            assert_eq!(current(&params).map(|p| p.name), Some(preset.name));
            // The global controls don't count.
            set_plain(&params.mix, 0.3);
            set_plain(&params.output, -3.0);
            assert_eq!(current(&params).map(|p| p.name), Some(preset.name));
        }
        set_plain(&params.fine, 1.5);
        assert!(current(&params).is_none());
    }

    #[test]
    fn unity_output_gain_is_exact() {
        assert_eq!(util::db_to_gain(0.0), 1.0);
    }
}
