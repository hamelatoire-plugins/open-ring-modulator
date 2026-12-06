# Open Ring Modulator

A ring modulator and frequency shifter in VST3 and CLAP formats (plus Audio Unit on macOS),
written in Rust with [nice-plug](https://codeberg.org/RustAudio/nice-plug) and egui. Multiply
the sound by a carrier oscillator for clangy, bell-like sidebands, or move every frequency by
the same number of Hz with a single-sideband shifter, and watch the spectrum move as you play.

<img src="docs/screenshots/plugin.png" alt="Open Ring Modulator in ring mode: the input's spectrum in grey and the output's in orange with the carrier marked, the carrier's sine for both channels, the LFO's sweep range, and the ring, shift and output knobs in the simple view" width="760">

- **Two modes**, switched with a 10 ms crossfade so it never clicks:
  - **Ring**: the input times a **carrier** from 0.1 Hz to 5 kHz, a **sine**, **triangle**,
    **square** or **saw** (the square and saw band-limited). Each partial splits into its sum
    and difference with the carrier. Below about 20 Hz it's a tremolo.
  - **Shift**: every frequency moves by the same number of Hz, from -2 kHz to +2 kHz, with a
    **fine** control of ±10 Hz on top. The unwanted sideband stays at least 35 dB down.
- **Stereo**: in shift mode the right channel shifts the other way; in ring mode its carrier
  runs a quarter cycle ahead of the left's.
- **Modulation** of the carrier or the shift from a sine **LFO** (0.02 to 20 Hz) or the input's
  **envelope**, by up to four octaves either way.
- **Feedback** up to 95% through a soft limiter: rising or falling spirals in shift mode,
  denser sidebands in ring mode.
- **Mix** with the dry sound (at 0% the input comes through bit for bit) and **Output** gain.
- **Factory presets** for both modes: Bell Tones, Robot Voice, Choppy Tremolo, Clanging Metal,
  Drifting Sidebands and Envelope Growl ring; Wide Detune, Endless Rise, Endless Fall, Off-Key
  Shimmer and Seasick Drop shift. They leave the mix and output where they are, and the menu
  shows a preset's name until a knob moves.
- **User presets**: save the current settings under a name, then load or delete them from the
  same menu. Each is a JSON file in `Documents\Hamelatoire\Open Ring Modulator\Presets` on
  Windows, `~/Documents/Hamelatoire/Open Ring Modulator/Presets` on Linux, or
  `~/Library/Audio/Presets/Hamelatoire/Open Ring Modulator/Presets` on macOS, which the menu's
  Folder button opens. Share one by sending the file. See [ADR 0015](docs/adr/0015-user-presets.md).
- The **input's and output's spectra**, live, with the carrier or the shift marked; the
  **carrier's waveform** or a **phasor** turning with the shift; and where the modulation has
  moved the frequency within its range.
- **Simple and advanced views**, picked at the top. Simple shows the frequency and waveform, the
  shift, mix and output; advanced adds fine shift, stereo, modulation and feedback. Hidden
  controls keep shaping the sound, and the simple view names any that are changed. The preset
  menu works in both.
- Mono or stereo, with **no latency**. Drag the corner to resize the window. Drag a knob up or
  down to turn it, hold Shift for fine steps, and double-click to reset it.

<img src="docs/screenshots/shift.png" alt="Open Ring Modulator in shift mode: the output's spectrum moved up from the input's, an arrow showing a 29 Hz shift, a phasor for the left and right channels turning opposite ways, and the advanced view's knobs" width="760">

## How it works

Ring modulation multiplies the input by the carrier ([`src/oscillator.rs`](src/oscillator.rs),
[ADR 0004](docs/adr/0004-carrier-multiplies-the-dry-input-with-band-limited-waveforms.md)).
Frequency shifting splits the input into two copies 90° apart at every frequency with two
chains of IIR all-pass filters ([`src/hilbert.rs`](src/hilbert.rs),
[ADR 0003](docs/adr/0003-iir-all-pass-hilbert-shifter-with-no-latency.md)), multiplies them by a
cosine and a sine at the shift frequency and adds them, so one sideband cancels and the other
stays. All-pass filters need no lookahead, so there's no latency to report.
[`src/modulator.rs`](src/modulator.rs) wires them together with the LFO, the envelope follower
([`src/envelope.rs`](src/envelope.rs)), feedback and the mix. Nothing is allocated on the audio
thread: it hands the editor its input and output through lock-free sample rings, and the editor
runs the FFT ([ADR 0007](docs/adr/0007-spectrum-measured-on-the-gui-thread.md)).

Decisions behind the design, and the alternatives that were turned down, are recorded in
[`docs/adr/`](docs/adr). Check there before changing how something works. An ADR marked
`proposed` isn't built on `main` yet.

## Building

```sh
cargo xtask bundle ring_modulator --release
```

This writes `target/bundled/OpenRingModulator.vst3` and `OpenRingModulator.clap`. On Windows, copy them to
`C:\Program Files\Common Files\VST3` and `C:\Program Files\Common Files\CLAP`, or use the
installer below.

Every push to `main` and every pull request is built for Windows, Linux and macOS (universal:
Apple Silicon and Intel) by `.github/workflows/build.yml`. The bundles are attached to each run
as artifacts. A pull request that only changes the website or documentation (`site/`, `docs/`,
`.claude/`, `.github/workflows/pages.yml` or any `.md` file) skips the build steps, so its
required checks pass at once.

The macOS build also has `OpenRingModulator.component`, an Audio Unit for Logic, GarageBand and other
hosts that only load Audio Units. It's the CLAP wrapped with
[clap-wrapper](https://github.com/free-audio/clap-wrapper), with the CLAP inside it, so it works
on its own. To build it on a Mac, run `./au/build.sh` after
`cargo xtask bundle-universal ring_modulator --release`. CI checks it with Apple's `auval`.

The macOS builds aren't signed, so macOS blocks them at first. After copying them to
`~/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/CLAP` and
`~/Library/Audio/Plug-Ins/Components`, clear the quarantine flag with
`xattr -dr com.apple.quarantine` on each bundle.

There's also a standalone app:

```sh
cargo run --release --bin ring-modulator-standalone -- --input-device ""
```

An empty `--input-device` lists the available inputs. Pass one of the names to process it. If
WASAPI complains about the buffer size, pass `--sample-rate` and `--period-size` to match the
interface, such as `--sample-rate 44100 --period-size 1024`.

### Installing on Windows with the wizard

Download `open-ring-modulator-<version>-windows-setup.exe` from the
[latest release](https://github.com/hamelatoire-plugins/open-ring-modulator/releases/latest) and run
it. It asks for administrator rights, then has a checkbox for each format: VST3 goes to
`C:\Program Files\Common Files\VST3` and CLAP to `C:\Program Files\Common Files\CLAP`. Run it
again to update. The installer isn't signed, so SmartScreen may warn about it. Choose
"More info", then "Run anyway".

To build the installer yourself, install [Inno Setup](https://jrsoftware.org/isinfo.php) 6,
bundle the plugin, then run `installer/windows/build.ps1`:

```powershell
cargo xtask bundle ring_modulator --release
./installer/windows/build.ps1
```

It writes the installer to `target/installer/`.

### Installing on macOS with the installer

Download `open-ring-modulator-<version>-macos.pkg` from the
[latest release](https://github.com/hamelatoire-plugins/open-ring-modulator/releases/latest) and open it.
Choose **Customize** to untick formats. The plugin (universal: Apple Silicon and Intel) goes to
`/Library/Audio/Plug-Ins/VST3`, `.../CLAP` and `.../Components` (the Audio Unit),
so the installer asks for an administrator password. Open a newer one to update.

The package isn't signed or notarized yet, so macOS refuses to open it at first:

- **macOS 15 Sequoia and later:** click **Done**, open **System Settings → Privacy & Security**,
  scroll down to the message about the package and click **Open Anyway**, then confirm with your
  password.
- **macOS 14 and earlier:** Control-click (or right-click) the package in Finder, choose
  **Open**, then **Open** again in the dialog.

Plugins installed by the package aren't quarantined, so they load without the `xattr` step the
zip needs. If you copied the plugin to `~/Library/Audio/Plug-Ins` before, delete that copy so
your host doesn't list it twice. macOS has no uninstaller for packages: to remove the plugin,
delete its bundles from the folders above, then forget its receipts:

```sh
pkgutil --pkgs | grep com.hamelatoire.open-ring-modulator
sudo pkgutil --forget com.hamelatoire.open-ring-modulator.vst3   # and .clap, .au
```

To build the package yourself on a Mac, bundle the plugin and the Audio Unit as above, then run
`./installer/macos/build.sh`. It writes the package to `target/installer/`. See
[ADR 0013](docs/adr/0013-macos-installer-with-pkgbuild.md).

### Installing on Linux with a package

Each release has a package for each distribution family, from the
[latest release](https://github.com/hamelatoire-plugins/open-ring-modulator/releases/latest):

- Debian and Ubuntu: `open-ring-modulator-<version>-linux-amd64.deb`, with `sudo apt install ./<file>`
- Fedora: `open-ring-modulator-<version>-linux-x86_64.rpm`, with `sudo dnf install ./<file>`
- Arch: `open-ring-modulator-<version>-linux-x86_64.pkg.tar.zst`, with `sudo pacman -U ./<file>`

The plugins go to `/usr/lib/vst3/OpenRingModulator.vst3` and `/usr/lib/clap/OpenRingModulator.clap`,
where hosts look by default. Installing needs root. Remove the plugin with the same package manager:
`sudo apt remove open-ring-modulator`, `sudo dnf remove open-ring-modulator` or
`sudo pacman -R open-ring-modulator`.

Without root, copy the bundles into `~/.vst3` and `~/.clap` from the zip instead. Then your host
may list the plugin twice if the package is installed too.

To build the packages yourself, bundle the plugin, then run `./installer/linux/build.sh`. It
builds whichever of `dpkg-deb`, `rpmbuild` and `makepkg` is installed, and writes to
`target/installer/`. Run `makepkg` as a normal user. See
[ADR 0016](docs/adr/0016-linux-packages.md).

## Tests

```sh
cargo test --lib
```

The tests check that mix 0 passes the input through bit for bit in both modes, that ring
modulation by a sine leaves only the sum and difference (the input and the carrier more than
80 dB down), the square carrier's odd-harmonic sidebands, that the Hilbert filter's outputs are
90° apart and equally loud from 40 Hz to 15 kHz at 44.1, 48 and 96 kHz, that shifting moves
partials by the right amount up and down with the image at least 35 dB down, the stereo
opposite shift and quarter-cycle carrier, that a zero shift keeps the level, that the LFO and
the envelope move the frequency by the depth in octaves, that frequencies stay below Nyquist,
stability at maximum feedback with the tail decaying to silence, no NaNs or denormals from
extreme settings or NaN and infinite input, that switching the mode doesn't click, mono input,
the waveforms and the polyBLEP, the envelope follower, the editor's sample ring, that the simple view names the hidden controls that are changed and the view is saved with the session, that every
preset names real parameters in range, sets them and is recognised once applied, that a user
preset saves and loads back the same values (keeping the mix and output, ignoring unknown
parameters and filling missing ones with their defaults), that bad files are skipped, that
names are made safe for file names and that the presets folder is per plugin, and that
processing never allocates.

## Releases

To publish a [release](https://github.com/hamelatoire-plugins/open-ring-modulator/releases), add a
label to the pull request before merging it:

| Label           | Example         |
| --------------- | --------------- |
| `release:patch` | 0.1.4 → 0.1.5   |
| `release:minor` | 0.1.4 → 0.2.0   |
| `release:major` | 0.1.4 → 1.0.0   |

A merge without one of these labels publishes nothing. The release has the VST3 and CLAP
bundles for Windows, Linux and macOS attached, the Audio Unit in the macOS zip, the Windows and macOS
installers, and the Linux packages (.deb, .rpm and Arch). To publish a specific version, push a tag such as `v0.2.0`. See
[ADR 0009](docs/adr/0009-release-label-on-the-pull-request.md).

After a release, run `/update-website` in Claude Code. The skill in
`.claude/skills/update-website/` compares the site in `site/` with what the release contains,
then opens a pull request for whatever is out of date.

## Licence

GPL-3.0-or-later; see `COPYING`.
