---
status: accepted (built)
---

# Modulation moves the frequency in octaves, from an LFO or the input's envelope

The carrier's frequency (ring mode) or the shift (shift mode) can be moved by a sine **LFO** (0.02 to 20 Hz) or by the input's **envelope**: a peak follower with a 5 ms attack and a 150 ms release, mapping -48 dBFS to 0 dBFS onto 0 to 1, adapted from Open Auto Filter. **Depth** is in octaves, from -4 to +4: the frequency is multiplied by `2^(depth × modulation)`. The LFO swings it both ways around the knob's value. The envelope only moves it one way, up for a positive depth and down for a negative one.

In shift mode the shift in Hz is multiplied the same way, so its direction never flips and a shift of 0 stays 0.

## Considered Options

- **Depth in Hz:** linear sweeps sound uneven. A 200 Hz swing is huge at 50 Hz and barely audible at 2 kHz.
- **A tempo-synced LFO, like Open Chorus's:** useful, but more controls, so it's left out of the first version. Open Chorus's `src/lfo.rs` shows how to lock it to the song position if it's wanted later.
- **Envelope attack and release knobs:** two more knobs for a modest gain. The fixed times follow a playing dynamic closely without chattering on a low note.

## Consequences

- Frequencies are clamped below 45% of the sample rate, so a deep sweep at a high frequency can flatten at the top.
- Switching the source to LFO restarts the LFO from its middle, so turning it on never jumps.
