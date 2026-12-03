---
status: accepted (built)
---

# Simple and advanced views

The window has two views, picked with SIMPLE and ADVANCED at the top, beside the RING and SHIFT switch and the PRESET menu (which work in both):

- **Simple** (the default) shows what defines the sound: **Frequency** and the **waveform** for ring mode, **Shift** for shift mode, **Mix** and **Output**. The knobs of the mode that isn't active are dimmed, as in the advanced view. The spectrum and the carrier graph stay in both views.
- **Advanced** adds **Fine** and **Stereo** with the shift, the whole **modulation** section (source, depth, LFO rate) and **Feedback**.

The view only changes what's drawn. Every parameter keeps its ID and stays automatable in both views: hidden ones keep their values, keep shaping the sound, and switching views never changes the audio. The window size is the same in both views.

When a control the simple view hides is away from its default, the simple view says so in orange in the panel at the right of its knobs ("Also set in Advanced: Stereo, Feedback"). Clicking that line opens the advanced view. `RingModParams::hidden_changes` decides what counts: Fine, Stereo, the modulation source and Feedback. The modulation's depth and rate only matter through its source, so they don't count while it's off. Every factory preset that uses stereo, modulation or feedback therefore shows the note in the simple view, which is intended: it says what the preset does beyond the visible knobs.

The view is saved with the session in a `#[persist = "advanced_view"]` field, not a parameter, so hosts don't list it among the automatable parameters.

## Considered Options

- **Shrinking the window in the simple view:** the user picks the window size, and the graphs fill the space the knobs give up anyway.
- **Resetting the hidden controls when switching to simple:** switching views would change the sound, and switching back would lose settings.
- **A parameter for the view:** it would show up in the host's automation list, and automating a view makes no sense.
- **Opening sessions saved before this change in the advanced view:** sessions don't record the view they were made in, so they can't be told from new instances. The hidden-settings note covers them instead.

## Consequences

- `advanced_view` is a saved identity like the parameter IDs: renaming it resets every saved session to the simple view.
- A new control goes in one view or the other. If it goes in the advanced view only, add it to `hidden_changes`.
- `simple_view_flags_hidden_controls_that_shape_the_sound` and `the_view_is_saved_with_the_session` cover the note and the saving. How the views look still needs checking in a host or the standalone.
