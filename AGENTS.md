# Open Ring Modulator

A ring modulator and frequency shifter plugin (VST3 and CLAP, plus an Audio Unit on macOS) in Rust, built with nice-plug and egui: the input multiplied by a band-limited carrier, or shifted by a fixed number of Hz with an IIR all-pass Hilbert transformer, with LFO or envelope modulation of the frequency, feedback, stereo options, a dry/wet mix and a live spectrum. `README.md` covers the features, how to build it and the release process. `docs/adr/` records why things are the way they are: read the ADR before changing what it covers. An ADR marked `proposed` isn't built on `main`.

## Commands

```sh
cargo test --lib                                   # Hilbert filter, oscillator, envelope and engine tests
cargo xtask bundle ring_modulator --release        # target/bundled/OpenRingModulator.vst3 and .clap
cargo run --release --bin ring-modulator-standalone -- --input-device ""
```

Check changes to the editor in a host or the standalone, since the tests only cover the processing. Listen to changes to the carrier, the shifter or the modulation on real material too (voice, drums, guitar, pads): the tests check frequencies, sideband levels and stability, not how it sounds.

## Where things are

- `src/hilbert.rs`: the all-pass phase-difference network the shifter is built on (ADR 0003).
- `src/oscillator.rs`: the carrier's waveforms with polyBLEP, and the running phase (ADR 0004).
- `src/envelope.rs`: the envelope follower, adapted from Open Auto Filter (ADR 0005).
- `src/modulator.rs`: the engine: both modes and their crossfade, modulation, stereo, feedback (ADR 0006), mix and output gain.
- `src/lib.rs`: parameters, the lock-free sample rings for the editor (ADR 0007). `src/editor.rs`: the window and its FFT, with the simple and advanced views (ADR 0014). A new control goes in one view or the other; an advanced-only one also goes in `RingModParams::hidden_changes`.
- `src/presets.rs`: the factory presets (ADR 0012). `src/user_presets.rs`: the user presets, saved as JSON files (ADR 0015), copied unchanged from the other Hamelatoire plugins; a fix there goes to every plugin.
- `installer/`: the Windows wizard (`windows/`, ADR 0010), the macOS package (`macos/`, ADR 0013) and the Linux packages (`linux/build.sh`: .deb, .rpm and Arch, system-wide, ADR 0016).

## Rules the code depends on

- **Real-time safe `process`:** allocate nothing in `process` and never lock on the audio thread. `assert_process_allocs` fails debug builds that allocate in `process`, and `processing_never_allocates` and `pushing_to_the_ring_never_allocates` make the same check in the tests; keep them passing. The FFT runs in the editor, never in `process`.
- **Mix 0 is bit-transparent and there's no latency:** the dry path is never filtered or delayed, and the Hilbert filter needs no lookahead (`mix_zero_is_bit_transparent`, ADR 0003). A change that adds latency must report it from `activate()` and delay the dry path to match.
- **The shift's sign:** positive shifts up. `shifting_moves_every_frequency_by_the_same_hz` checks it, and the sign of the `q` term in `modulator.rs` depends on which way the Hilbert pair's quadrature runs.
- **No NaNs or denormals out:** non-finite input is treated as silence, the filter states and the feedback path are flushed, and feedback goes through a soft limit, capped at 95% (`no_nans_or_denormals_at_extreme_settings`, `stable_at_max_feedback`).
- **Saved identities are permanent:** hosts save the parameter `#[id]`s, the enum variant `#[id]`s, the `advanced_view` persist key (ADR 0014), the `user-preset` persist key (ADR 0015), `CLAP_ID`, `VST3_CLASS_ID`, the AU's manufacturer and subtype codes in `au/CMakeLists.txt` (ADR 0011), the installer's `AppId` (ADR 0010) the macOS package identifiers (ADR 0013) and the Linux package names (ADR 0016). Renaming one breaks every saved session or install, so add new ones beside the old ones.
- **GPL-3.0-or-later:** the project's licence (ADR 0002). A new dependency needs a GPL-compatible licence.

## Pull requests

- `main` only accepts pull requests, and a ruleset requires the checks `Build windows`, `Build linux` and `Build macos-universal` by name. Renaming the build job in `.github/workflows/build.yml` means updating the ruleset. Auto-merge is on, so a pull request can be set to merge once those checks pass.
- A merged pull request publishes a release only when it has a `release:patch`, `release:minor` or `release:major` label (ADR 0009). Leave the label to the user unless they name one.
- Commit with the GitHub noreply address. The repository is public, so personal email addresses, local paths and credentials stay out of commits.
- Stage files by exact path.
- Show visible changes with screenshots in the pull request description. For changes with nothing visible, say so instead.
- After a release, `/update-website` brings `site/` up to date with it.
