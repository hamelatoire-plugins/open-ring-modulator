//! The factory presets (ADR 0012).
//!
//! A preset is a list of parameter values by ID, in plain units (switches 0 or 1, choices by
//! their index). Any parameter a preset leaves out goes back to its default, so applying a
//! preset always lands on the same sound. The editor applies them through the host like any
//! other knob move, so they're undoable and automatable, and it shows a preset's name for as
//! long as every parameter still matches it.
//!
//! Choice indices: mode 0 ring, 1 shift; waveform 0 sine, 1 triangle, 2 square, 3 saw;
//! mod source 0 off, 1 LFO, 2 envelope.

use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;

pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub values: &'static [(&'static str, f32)],
}

pub const PRESETS: [Preset; 11] = [
    // Ring modulator.
    Preset {
        name: "Bell Tones",
        description: "A pure sine carrier in the upper mids: sums and differences that ring like struck metal",
        values: &[("mode", 0.0), ("frequency", 587.0), ("waveform", 0.0), ("stereo", 1.0)],
    },
    Preset {
        name: "Robot Voice",
        description: "A low triangle carrier that turns speech into a buzzing, synthetic voice",
        values: &[("mode", 0.0), ("frequency", 55.0), ("waveform", 1.0)],
    },
    Preset {
        name: "Choppy Tremolo",
        description: "A carrier below hearing: a throbbing tremolo, panning in stereo",
        values: &[("mode", 0.0), ("frequency", 3.0), ("waveform", 0.0), ("stereo", 1.0)],
    },
    Preset {
        name: "Clanging Metal",
        description: "A bright square carrier with feedback: dense, clattering, inharmonic sidebands",
        values: &[("mode", 0.0), ("frequency", 1_250.0), ("waveform", 2.0), ("feedback", 0.35)],
    },
    Preset {
        name: "Drifting Sidebands",
        description: "A sine carrier slowly swept two octaves each way by the LFO",
        values: &[
            ("mode", 0.0), ("frequency", 300.0), ("waveform", 0.0), ("stereo", 1.0),
            ("mod_source", 1.0), ("mod_depth", 2.0), ("lfo_rate", 0.15),
        ],
    },
    Preset {
        name: "Envelope Growl",
        description: "A saw carrier that climbs with the playing: harder hits growl higher",
        values: &[
            ("mode", 0.0), ("frequency", 80.0), ("waveform", 3.0),
            ("mod_source", 2.0), ("mod_depth", 3.0), ("feedback", 0.15),
        ],
    },
    // Frequency shifter.
    Preset {
        name: "Wide Detune",
        description: "Each side shifted a couple of Hz the opposite way: wide and restless, and a slow beating once Mix blends in the dry signal",
        values: &[("mode", 1.0), ("shift", 2.0), ("stereo", 1.0)],
    },
    Preset {
        name: "Endless Rise",
        description: "A slow upward shift fed back on itself: partials spiral upwards forever",
        values: &[("mode", 1.0), ("shift", 7.0), ("feedback", 0.75)],
    },
    Preset {
        name: "Endless Fall",
        description: "A slow downward shift fed back on itself: partials spiral downwards forever",
        values: &[("mode", 1.0), ("shift", -7.0), ("feedback", 0.75)],
    },
    Preset {
        name: "Off-Key Shimmer",
        description: "Everything moved up by the same Hz, so harmonic sounds turn bright and inharmonic",
        values: &[("mode", 1.0), ("shift", 120.0), ("stereo", 1.0)],
    },
    Preset {
        name: "Seasick Drop",
        description: "A deep downward shift that wobbles with a slow LFO",
        values: &[("mode", 1.0), ("shift", -180.0), ("mod_source", 1.0), ("mod_depth", 1.0), ("lfo_rate", 0.25)],
    },
];

/// The parameters a preset doesn't set itself: the global ones, which stay where the user
/// put them.
pub const KEPT: [&str; 2] = ["mix", "output"];

impl Preset {
    /// The normalized value this preset gives the parameter, or `None` for one it keeps.
    ///
    /// # Safety
    ///
    /// `param` must point into parameters that are still alive.
    pub unsafe fn target(&self, id: &str, param: ParamPtr) -> Option<f32> {
        if KEPT.contains(&id) {
            return None;
        }
        unsafe {
            Some(match self.values.iter().find(|(i, _)| *i == id) {
                Some(&(_, plain)) => param.preview_normalized(plain),
                None => param.default_normalized_value(),
            })
        }
    }

    /// Whether every parameter matches this preset.
    pub fn matches(&self, params: &dyn Params) -> bool {
        params.param_map().into_iter().all(|(id, ptr, _)| unsafe {
            self.target(&id, ptr).is_none_or(|t| (ptr.unmodulated_normalized_value() - t).abs() < 1e-4)
        })
    }

    /// Sets every parameter through the host, as one gesture per parameter.
    pub fn apply(&self, params: &dyn Params, gui: &GuiContext) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = self.target(&id, ptr) {
                    gui.raw_begin_set_parameter(ptr);
                    gui.raw_set_parameter_normalized(ptr, t);
                    gui.raw_end_set_parameter(ptr);
                }
            }
        }
    }
}

/// The preset the parameters match, if any.
pub fn current(params: &dyn Params) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.matches(params))
}
