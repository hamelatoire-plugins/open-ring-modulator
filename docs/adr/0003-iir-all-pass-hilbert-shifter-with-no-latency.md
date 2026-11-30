---
status: accepted (built)
---

# The frequency shifter uses an IIR all-pass Hilbert transformer, with no latency

A frequency shifter needs the input's analytic signal: the input plus a copy 90° out of phase at every frequency (its Hilbert transform). Multiplying those by a quadrature oscillator and adding them keeps one sideband and cancels the other, so every partial moves by the same number of Hz. `src/hilbert.rs` builds the pair from two chains of four second-order all-pass sections, `H(z) = (a² - z⁻²) / (1 - a²·z⁻²)`, with the published coefficients of Olli Niemitalo's phase-difference network. The first chain is delayed by one sample. The two outputs stay within 2° of 90° apart from 40 Hz to 15 kHz at 44.1 to 96 kHz, which keeps the unwanted sideband at least 35 dB down (`shifting_moves_every_frequency_by_the_same_hz`).

All-pass filters only change the phase and look at no future samples, so the plugin reports no latency. A mix of 0 is the input bit for bit, because the dry path is never filtered.

## Considered Options

- **An FIR Hilbert transformer:** linear phase, so the shifted sound keeps its transients exactly. But a filter good down to 40 Hz needs a few thousand taps and half of them as latency (about 30 ms), which the plugin would have to report and the dry path would have to match.
- **FFT-based shifting:** precise, but block-based, with latency and smearing on transients.

## Consequences

- The in-phase output is an all-passed copy of the input, not the input itself. At a shift of 0 Hz the wet signal has the input's spectrum with a different phase, so mixing it with the dry signal colours the sound like a phaser. Analogue shifters behave the same way.
- Below about 30 Hz (60 Hz at 96 kHz) the outputs drift from 90° and some of the other sideband comes through, so bass fundamentals shift slightly less cleanly than mids.
- The coefficients don't depend on the sample rate. The network's band is a fraction of it, so at 96 kHz it starts an octave higher and reaches further up.
