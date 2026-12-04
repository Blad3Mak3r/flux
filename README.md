<div align="center">

<img src="branding/app-icon.png" alt="Xhape app icon: a green X projected onto a skewed quad with a square handle on each corner, on a dark rounded square" width="132">

# Xhape

**Professional live visuals and show control for the stage.**

A desktop application for live entertainment: perform video live in VJ mode, or run a timecoded show in CUE mode.

<p>
  <img alt="Status: early development" src="https://img.shields.io/badge/status-early%20development-83F300?style=flat-square&labelColor=101820">
  <img alt="Version 0.6.1" src="https://img.shields.io/badge/version-0.6.1-BAFF42?style=flat-square&labelColor=101820">
  <img alt="Tauri v2" src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&labelColor=101820&logo=tauri&logoColor=white">
  <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-DEA584?style=flat-square&labelColor=101820&logo=rust&logoColor=white">
  <img alt="React 19" src="https://img.shields.io/badge/React-19-61DAFB?style=flat-square&labelColor=101820&logo=react&logoColor=white">
  <img alt="Windows, macOS, Linux" src="https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-8A9BA8?style=flat-square&labelColor=101820">
</p>

[VJ mode](#vj-mode) ·
[CUE mode](#cue-mode) ·
[Download](#download) ·
[Documentation](#documentation) ·
[Building from source](#building-from-source) ·
[Status](#status)

<br>

<img src="site/public/img/vj-workspace.webp" alt="Xhape VJ mode playing the Club night sample show: the clip grid with its layers, decks and crossfader, the composition bar with the tempo, and the monitors" width="860">

<sub>VJ mode playing a sample show. A real screenshot of the app.</sub>

</div>

<br>

## What is Xhape

Xhape is a desktop application for people who run the visuals and the technical side of live shows. It has two modes:
VJ mode, a clip launcher for performing video live on one or many screens, and CUE mode, a timeline that generates
timecode and fires cues for the show's lights, video, sound and operators. Both are controlled from the keyboard, MIDI
controllers and OSC, and both treat a missing device as a normal state to explain and fix, never as a reason to
refuse to open a project.

It is made for:

- **VJs and video designers** performing live or building projection-mapped shows.
- **Lighting, video and sound technicians** who run a show from timecode, often in a dark booth under pressure.
- **Musical directors and musicians** playing with backing tracks that must stay locked to the show's cues.
- **Production companies and touring shows** that move the same show between venues and computers.

## Two modes, one app

VJ and CUE are two independent applications in one. The mode is chosen when a project is created (**New VJ show** or
**New cue show** in the File menu) and cannot be changed afterwards. The two share no show content: a VJ show has
none of the timeline's tracks or transport, and a cue show has no clip grid.

| | VJ mode | CUE mode |
| --- | --- | --- |
| **For** | Performing video live | Running a timecoded show |
| **Core** | A grid of clips, layers and decks mixed into one composition | A timeline of tracks, cues and timecode |
| **Driven by** | Your hands, a controller, OSC, the BPM clock | The timeline's clock, a setlist, GO |
| **Sends** | Picture to one or many screens, optionally a recording | LTC, MTC, MIDI, OSC, DMX, audio and video |

## VJ mode

Launch clips by hand, mix layers into one composition and send it to your screens. Full guide:
[VJ mode](docs/vj-mode.md).

### Performance

- **Clip grid.** Up to 16 layers and 64 columns per deck, with up to 32 decks switched by tabs. Global layers keep
  their clips across decks. Launch a clip or a whole column, and quantize launches to the beat, bar or N bars.
- **Clips.** Videos, still images (SVG is drawn as vectors), generators and live inputs, with a per-clip transport,
  transform (position, scale, rotation, anchor) and crop.
- **Groups, crossfader and master controls.** Layer groups, an A/B crossfader, eject, blackout and a composition master.
- **Autopilot.** A layer plays its clips one after the other by itself: next, previous or random.
- **Layer routing and masks.** Use a layer as the picture source or luminance mask of another.

### Visuals

- **39 built-in effects** in seven categories (colour, distort, blur and edges, glitch, stylise, time and feedback),
  on a clip, a layer, a group or the whole composition, with solo, dry/wet and saved presets.
  See [VJ effects](docs/vj-effects.md).
- **10 generators**: solid colour, strobe, gradient, colour bars, noise, text block, outline, chaser, live input
  (camera or capture card) and graph. See [VJ generators](docs/vj-generators.md).
- **29 blend modes**, plus transitions between clips. See [VJ blend modes](docs/vj-blend-modes.md).
- **Graph editor.** A node editor to build your own generators, effects and mixers, with subgraphs and macros, shader
  nodes and ISF import. See [Graph editor](docs/vj-graph-editor.md).
- **Modulation.** Move effect and generator numbers with LFOs and audio analysis.
- **HAP.** Convert large videos to HAP for instant seeking, with HAP Alpha keeping transparency.

### Tempo and sync

- **BPM bar.** Tempo from 20 to 400 BPM with tap, halve and double, nudge, resync and pause. Beat-based clips, effects
  and modulation follow it.
- **Ableton Link.** Share tempo and beat phase with other applications on the network.
- **MIDI clock out.** Send the show's tempo to other gear.
- **Timecode clock.** Run on Xhape's own clock, or show the LTC or MTC another machine sends.

### Control

- **Map mode.** Learn a control by moving it: MIDI notes and controllers, OSC, DMX (Art-Net) and keyboard keys,
  with pad LED feedback and OSC feedback.
- **Dashboards.** Eight knobs on the composition, plus dashboards for a layer or a clip.

### Output

- **Advanced Output.** Screens with slices, corner pinning, soft edges and masks, laid out over a picture of the
  composition. Several screens, each on its own display.
- **Test card.** A per-slice card to line up projectors and LED walls.
- **Recording.** Record the composition to a HAP file, with the grid's sound.
- **Snapshot.** Save a PNG of the composition at full size.
- **Monitors.** Up to 8 monitors of the composition, a clip, a layer, a group or a screen.

### Workflow

- **Panels and layouts.** Dock panels as you like and save the layout per computer.
- **Presets and templates.** Save effect presets and whole show structures, and start a new show from a template.
- **Media browser.** Search, favourites, preview on hover and a media library shared by all VJ projects.

## CUE mode

Build a show on a timeline and run it from a clock that generates timecode. The Edit view is the editor; the Live view
runs the show.

<div align="center">

<img src="docs/screenshots/edit-1440.jpg" alt="Xhape Edit view while playing: the timecode readout and transport on top, then an audio track, a video track with thumbnails, operator notes, MIDI Show Control cues and OSC cues under the playhead" width="860">

<sub>The Edit view playing a sample show, at twice the pixel density. A real screenshot of the app.</sub>

</div>

### Timeline and tracks

- **Timelines.** Several timelines per project, each with its own tracks, frame rate and start offset.
- **Tracks.** Audio, notes, MIDI, OSC, DMX, video and spoken operator tracks.
- **Audio.** Import wav, aiff, flac, mp3 and ogg, with tempo detection and a metronome click.
- **Editing.** Multiple selection, ripple, markers, regions and a tempo map, zoom to fit and keyboard shortcuts.
  See [Editing the timeline](docs/timeline-editing.md).
- **Spoken operator tracks.** Write dialogue and attach generated speech (ElevenLabs, with your own API key) or
  imported and microphone-recorded audio. Generated speech is archived in the project, so it plays offline.

### Timecode and cues

- **LTC** through an audio interface and **MTC** through a MIDI port, at 24, 25, 29.97 drop-frame and 30 fps.
- **MIDI cues.** Notes, control and program change, MIDI Show Control and SysEx.
- **OSC cues** over UDP.
- **DMX lighting.** Scenes over Art-Net and sACN that fade the lights in step with the timeline.
- **Video.** Clips on one or many screens, with slices, soft edges and masks.
- **Seeking never replays** the events it jumped over.
- **Cue sheet.** Export the cue list for the active timeline or all of them as a CSV or a print-ready HTML page.

### Run the show

- **Live view.** A read-only operating screen: a timecode readable at a glance, the running cue with its countdown,
  what is on standby, the operator notes and the whole cue list.
- **Setlists.** Order timelines into a show with repeated or omitted entries, manual or automatic transitions, waits
  and loops with devamp, driven by a GO action.
- **Remote control.** Start, stop, move between cues and timelines, and switch views from a MIDI controller (pads
  learned by touching them) or from OSC over UDP and TCP, for example a Stream Deck. Xhape stays the master clock.
- **Per-track audio routing.** Send each track to a named destination or to Silent, and let each computer map
  destinations to its own interfaces and channels.

## Built for the stage

- **Linked media.** Audio, video and images are linked by path (a video can be several GB). Missing files show as
  offline and can be relinked or searched for, and **Collect media** gathers everything beside the project to move it.
- **Portable projects.** A `.xhape` file is a zip with `project.json`.
- **Hardware is a normal state.** A missing audio, MIDI or display device is explained and fixable, and never blocks
  opening a project.
- **Diagnostics.** A rotating log and a one-click zip of logs plus a system and device report, from the Help menu.
- **English and Spanish.** The language is saved per computer.
- **Automatic updates.** The app updates itself on Windows and for the Linux AppImage, and refuses to update while the
  transport is playing.
- **Platforms.** Windows and Linux releases are published. macOS release builds are not available yet.

## Download

Get the latest release from [GitHub Releases](https://github.com/Blad3Mak3r/xhape/releases/latest): a setup `.exe` for
Windows x64, and `.deb`, `.rpm` and `.AppImage` packages for Linux. More at [xhape.app](https://xhape.app).

## Documentation

The guides are published at [xhape.app/docs](https://xhape.app/docs/), built from the files below.

| Guide | Covers |
| --- | --- |
| [VJ mode](docs/vj-mode.md) | The clip grid, layers, tempo, mapping, output and recording. |
| [VJ effects](docs/vj-effects.md) | Every effect and the effect stacks. |
| [VJ generators](docs/vj-generators.md) | The clips Xhape draws itself. |
| [VJ blend modes](docs/vj-blend-modes.md) | How layers mix. |
| [Graph editor](docs/vj-graph-editor.md) | Building generators, effects and mixers from nodes. |
| [Video and projection mapping](docs/video-output.md) | Video clips, output screens, slices, soft edges and masks. |
| [Video decoding](docs/video.md) | Why FFmpeg, frame-exact decoding and what building needs. |
| [Project format](docs/project-format.md) | The `.xhape` archive: layout, fields and versioning. |
| [Editing the timeline](docs/timeline-editing.md) | Selection, ripple, markers, regions and the tempo map. |
| [Timecode signals](docs/timecode-signals.md) | How LTC and MTC are encoded and sent. |
| [DMX lighting](docs/dmx-lighting.md) | DMX tracks and scenes over Art-Net and sACN. |
| [Setlists and show operation](docs/setlists.md) | Preparing and running a setlist, GO and transitions. |
| [Remote control](docs/remote-control.md) | MIDI controllers and OSC as a remote. |
| [OSC API](docs/osc-api.md) | The `/xhape/...` addresses, queries and feedback. |
| [Audio routing](docs/audio-routing.md) | Per-track destinations and per-computer interfaces. |
| [Voice operator](docs/voice-operator.md) | Spoken operator tracks. |
| [Diagnostics](docs/diagnostics.md) | Logs and the diagnostics export. |
| [Privacy policy](docs/privacy.md) | Local data and network connections. |
| [Releasing](docs/releasing.md) | Publishing a version and how the app updates itself. |

Product intent and visual language live in [PRODUCT.md](PRODUCT.md) and [DESIGN.md](DESIGN.md).

## Building from source

**Prerequisites**

- [Node.js](https://nodejs.org/) and npm
- The [Rust toolchain](https://rustup.rs/) (edition 2024)
- The [Tauri v2 system dependencies](https://v2.tauri.app/start/prerequisites/) for your platform
- FFmpeg's development files, for video (see [Video decoding](docs/video.md#building); on Windows, `pwsh scripts/fetch-ffmpeg.ps1`)
- For real output: an audio interface, a MIDI interface and/or displays, depending on the mode

**Run it, build a bundle, check your changes**

```bash
npm install
npm run tauri dev      # run the desktop app
npm run tauri build    # production bundle
npm run typecheck      # TypeScript
npm test               # frontend unit tests
```

```bash
cd src-tauri
cargo fmt --all --check
cargo clippy --workspace --all-targets
cargo test --workspace
```

> [!NOTE]
> Test Xhape through `npm run tauri dev`, not the Vite dev server in a browser. The UI depends on the Rust backend
> for cues, transport, devices and project files, and it only behaves truthfully inside Tauri.

**The backend does the thinking, the frontend does the showing.** All logic and every complex operation lives in
Rust; the UI renders what the backend sends and forwards the user's intent.

### Project layout

```text
src/             React + TypeScript UI (VJ, Edit, Live, preferences, i18n)
src-tauri/       Tauri app crate and Cargo workspace root
  crates/        Logic that does not depend on Tauri
branding/        Logo and app icon
docs/            Specs and guides
```

| Crate | Holds |
| --- | --- |
| `xhape-core` | Frame rates, timecode and the sample clock. |
| `xhape-project` | The `.xhape` model, archive, migrations and the editing session. |
| `xhape-audio` | Audio decoding, waveform peaks and tempo detection. |
| `xhape-engine` | Transport, LTC and MTC, mixer, cues, outputs, device lookup and cue firing (MIDI, OSC). |
| `xhape-video` | Video decoding through FFmpeg and the timecode-to-frame mapping. |
| `xhape-render` | GPU drawing (wgpu) of the video frames on the output windows. |
| `xhape-text` | Fonts and the rasterising of text for the Text Block generator. |
| `xhape-link` | The Ableton Link session that shares the VJ tempo and beat phase. |
| `xhape-capture` | Live video inputs: cameras and capture cards. |
| `xhape-hardware` | The computer's CPU, memory and GPU load shown beside the VJ output. |
| `xhape-svg` | SVG files drawn as vectors at any size. |
| `xhape-voice` | Speech generation for operator tracks. |

## Status

Xhape is in early development (`0.6.1`).

| Available today | Not built yet |
| --- | --- |
| **VJ:** clip grid with layers, groups and decks, quantized launch | **CUE:** chasing an external timecode |
| **VJ:** 39 effects, 10 generators, 29 blend modes and the Graph editor | macOS release builds |
| **VJ:** BPM bar, Ableton Link, MIDI clock, map mode with LED and OSC feedback | **VJ:** clip triggering from timecode |
| **VJ:** Advanced Output with slices, soft edges and masks; recording | **VJ:** image sequences as clips |
| **CUE:** several timelines, audio, notes, MIDI, OSC, DMX and video tracks | **VJ:** parameter envelopes with keyframes |
| **CUE:** LTC and MTC generation with a full transport | **VJ:** mesh warping and pixel mapping |
| **CUE:** Live view, setlists with GO, spoken operator tracks | |
| **CUE:** MIDI and OSC remote control, with lit pads | |

## Contributing

Read [AGENTS.md](AGENTS.md) first: it covers the architecture rules, conventions, the testing approach and the git
workflow. In short, code, docs and commit messages are in English, work happens on a branch and goes through a pull
request, and every user-facing string goes through `src/i18n`.

## License

Xhape is licensed under the GNU General Public License, version 3 or (at your option) any later version.
See [LICENSE](LICENSE).

Xhape™ and the Xhape logo are trademarks of Juan Luis Caro Benito. See [TRADEMARKS.md](TRADEMARKS.md).

The Windows build includes the Steinberg ASIO SDK (`third_party/asiosdk`), used under its GPLv3 option. ASIO is a trademark of Steinberg Media Technologies GmbH.
