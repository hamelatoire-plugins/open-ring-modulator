---
status: accepted (built)
---

# Feedback goes through a soft limit, and the two modes crossfade

**Feedback** (0 to 95%) adds the last wet sample back to the input before the effect. With the frequency shifter each pass moves the sound by the shift again, so partials climb or fall in a spiral. With the ring modulator it builds denser, clangier sidebands. The fed-back sample passes through a soft limiter, a rational tanh approximation that is unity for small signals and reaches ±1 at ±3. Even at 95% the loop can ring but never runs away (`stable_at_max_feedback`), and states below 1e-20 are flushed so a tail decays to true silence.

Both effects run on every sample whichever mode is selected, and switching the mode crossfades them over 10 ms, so the switch doesn't click (`switching_the_mode_crossfades`). Since the Hilbert filter always runs, its state is ready when shift mode fades in.

## Considered Options

- **A feedback delay line of milliseconds rather than one sample:** gives spaced, echoing spirals, and could come later. A one-sample loop keeps the effect immediate and needs no buffer.
- **Hard clipping in the loop:** simpler, but harsh when the loop gets loud.
- **Only computing the selected mode:** saves a little CPU, at the cost of a click on every switch and a cold filter when shifting starts.

## Consequences

- Each sample costs a Hilbert filter and a carrier read on every channel in both modes. That's still cheap: 16 all-pass sections and a few trigonometric calls per channel.
