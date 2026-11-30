---
status: accepted (built)
---

# The editor measures the spectrum on the GUI thread from a lock-free sample ring

The editor draws the input's and output's spectra as they move. The audio thread only writes the mono sums of its input and output into two rings of 8192 atomics (`SampleRing` in `src/lib.rs`), with no lock and no allocation. Every frame, the editor reads the latest 4096 samples of each and runs a Hann-windowed FFT with `realfft`, showing peaks that fall back at 60 dB per second.

## Considered Options

- **Running the FFT on the audio thread, as Open Spectrum Analyzer does:** precise timing and a fixed analysis rate, but the audio thread would pay for an FFT that is only drawn while the window is open.
- **A mutex around a shared buffer:** simpler, but the audio thread must never wait on the GUI.

## Consequences

- A frame can mix samples from two blocks. In a spectrum display that's invisible.
- With the window closed nothing is analysed. The audio thread's only cost is writing two atomics per sample.
- `process` writes the mono sums into scratch buffers sized in `activate()`, so it never allocates.
