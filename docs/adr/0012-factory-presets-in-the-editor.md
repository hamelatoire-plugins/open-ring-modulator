---
status: accepted (built)
---

# Factory presets are applied by the editor through the host

The editor has a preset menu with eleven factory presets, six for the ring modulator (Bell Tones, Robot Voice, Choppy Tremolo, Clanging Metal, Drifting Sidebands, Envelope Growl) and five for the frequency shifter (Wide Detune, Endless Rise, Endless Fall, Off-Key Shimmer, Seasick Drop). A preset is a list of parameter IDs and plain values in `src/presets.rs`, including the mode; any parameter it leaves out goes back to its default, so applying a preset always gives the same sound. Mix and output are left where they are, so a preset can be auditioned at the user's level and blend.

Applying a preset sets each parameter through the host like a knob move, so it's undoable and recorded by automation. There's no preset parameter and nothing extra saved with the session: the menu shows a preset's name for as long as every parameter matches it, and "Custom" once something moves. The same approach as Open Lo-Fi's.

## Considered Options

- **A preset parameter the host can automate:** switching it would have to set every other parameter from the audio thread, which hosts don't expect, and its saved value could disagree with the knobs.
- **The host's own preset system:** it differs per format and host, and CLAP presets need a preset-discovery factory nice-plug doesn't provide.
- **Presets that keep the mode:** half of them would sound like nothing on the other mode, since each mode's knobs are idle in the other.

## Consequences

- Adding a preset is a new entry in `PRESETS`. Tests check that every value names a real parameter and fits its range, that applying one sets its parameters and leaves mix and output alone, and that an applied preset is recognised until a knob moves.
- Since mix is kept, the shifter presets that rely on beating with the dry signal (Wide Detune) say so in their description.
- The presets only use generic names. Don't name them after products or brands.
