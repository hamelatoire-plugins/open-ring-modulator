---
status: accepted (built)
---

# The ring modulator multiplies the dry input by a band-limited carrier

In ring mode the input (plus any feedback) is multiplied straight by the carrier, not by the Hilbert filter's all-passed copy. A sine carrier then gives exactly the sum and difference of each partial, and nothing of the input or the carrier (`ring_modulation_leaves_only_the_sum_and_difference`). The carrier is a sine, triangle, square or saw from 0.1 Hz to 5 kHz (`src/oscillator.rs`). The square and saw are corrected with polyBLEP at their steps: a ring modulator turns every alias of the carrier into an audible inharmonic sideband, so a naive square would add fizz that no filter afterwards could remove.

The **Stereo** switch runs the right channel's carrier a quarter cycle ahead of the left's. The two channels' sidebands then beat against each other and the sound widens, without changing its pitch content.

## Considered Options

- **Ring-modulating the Hilbert filter's in-phase output, so both modes share one path:** its phase shifts would make ring mode comb-filter against the dry signal below 100% mix, for no benefit.
- **A naive square and saw:** cheaper, but they alias audibly above a few hundred Hz.
- **Oversampling the whole effect:** cleaner for the triangle too, but more CPU for a small gain. The triangle's harmonics fall fast enough without it.

## Consequences

- Below about 20 Hz the ring modulator is a tremolo that flips the polarity every half cycle. That's expected, and why the range starts at 0.1 Hz.
- The triangle isn't band-limited. Its harmonics fall at 12 dB per octave, so its aliasing stays far below the sidebands.
