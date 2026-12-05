# VJ mode improvement plan

Audit of the VJ mode on 2026-12-02 (code read only; costs are inferred from the code, not measured). This file is the
working plan for VJ improvements: every agent (Claude Code, Codex) and every contributor follows it.

GPU performance follow-up on 2026-12-05 (static review; no runtime measurements yet). The owner has approved keeping
wgpu and the existing Tauri v2 + React/TypeScript desktop UI. Do not migrate to GPUI, replace wgpu with a Vulkan-only
renderer, or change the project's public format as part of this plan. Native graphics interoperability may be explored
behind the renderer/decoder abstraction when measurements justify it, with portable fallbacks.

## Rules for working from this plan

- Work in the order of [Order of work](#order-of-work) unless the owner picks other items. Name the item ids (`P1`,
  `F2`…) in the branch description, the commits' body and the PR.
- Re-check the evidence first: file and line references from 2026-12-02 or 2026-12-05 may have moved.
- When an item lands, set its **Status** to `done (#PR)`; when the owner drops it, `dropped` with one line of why.
  Add new findings at the end of their section with the next free id.
- Describe features by what Xhape does or lacks. Never describe or justify them by comparison with another product.
- Everything in AGENTS.md still applies (backend owns the logic, i18n, docs for every effect/generator/blend, git rules).

## Already done (do not propose again)

Graph Editor phases A–G (with subgraphs and macros, F17), the grid clip loader (PR #214), streamed clip
sound, clip context menu, SVG media, Outline and Chaser generators, NV12/P010 textures on d3d11va (zero-copy D3D12
was postponed and is now tracked as R10). Workers/OffscreenCanvas for monitors were studied and rejected; R11 does
not reopen that approach.

## 1. Stability on stage

| Id | Issue | Evidence | Proposal | Status |
| --- | --- | --- | --- | --- |
| P1 | Launching a grid clip opens its decoder cold, inside the deck mutex, on the render thread; stopped clips are closed (thread join) under the same lock; the first frame arrives one or two ticks late. No grid preload. | `xhape-video/src/deck.rs:676-720`, `player.rs:96`, `player.rs:163-170`, `decode.rs:812`, `deck.rs:400-403` | Open and close players on a worker outside the lock; keep the visible deck's clips (or the N most recent, with a memory budget) open; hold the previous frame until the new one is decoded. | done (this PR) |
| P2 | One deck mutex shared by every output window, monitors, preview, recorder and the status call; each window evaluates the whole grid every frame; heavy work (opens, joins, Text Block rasterising) runs inside it. | `src-tauri/src/video_output/render.rs:97-111`, `video_output/grid.rs:46-90`, `outputs.rs:102-106`, `deck.rs:608` | Evaluate the grid once per tick and share the result; no heavy work under the lock. | done (this PR) |
| P3 | A lost wgpu surface is never recovered: the output stays black, nothing is logged. | `xhape-render/src/lib.rs:490`, `video_output/render.rs:198-201` | Reconfigure or recreate the surface; count the event for the log lane. Check the wgpu version's semantics. | done (this PR) |
| P4 | Streamed clip sound keeps each voice's reading in 8 slots indexed `key % 8`; two voices in one slot overwrite each other and one plays silence. | `xhape-engine/src/streamed.rs:23`, `:222` | One slot per voice, assigned when the voice is created (at most 32). | done (this PR): `GridAudio::set` gives each voice of a sound its own slot, 32 per sound. |
| P5 | Grid sound resyncs to the wall clock with an unramped jump when drift reaches 30 ms: periodic clicks with a drifting device clock. | `xhape-engine/src/grid_audio.rs:28-30`, `:349-353` | Correct drift gradually (tiny rate change) or with a short crossfade. | done (this PR): the clock bends its pace by at most 0.2 % toward the wall clock; only a gap of 250 ms jumps. |
| P6 | The GPU monitor path falls back to the CPU for the whole session after one readback over 1 s (e.g. first shader compile). | `video_output/monitor_gpu.rs:86-103` | Retry after a while; do not count the first draw. | done (this PR) |
| P7 | A MIDI input is not reopened after the controller is unplugged and plugged back (the LED output is). | `src-tauri/src/control/open.rs:78-99`, `control/commands.rs:19-32`, `control/lights.rs:104-131` | Let the 1 s port watch reopen the input. | open |
| P8 | Performance controls are project edits: deck select, layer bypass/solo, BPM, tap, Link, clock source enter undo and mark the project unsaved; a MIDI BPM sweep adds one undo step per batch (history limit 200). | `src/vj/DeckPanel.tsx:45`, `LayerHeader.tsx:70,72`, `CompositionBar.tsx:75,80,136,183`, `xhape-project/src/vj_mapping/react.rs:173-175`, `vj/op.rs:516-537` | Owner decides: treat them as live state like the crossfader, or at least make BPM a preview op. | open (needs decision) |
| P9 | During a MIDI gesture the backend emits the whole project to the window every 33 ms and the window sends it back through `project_sync`; a window edit during the gesture overwrites the controller's value with the window's older copy. | `src-tauri/src/vj_control.rs:45,68-84`, `src/state/persist.ts:49-51`, `commands.rs:577` | Push only the changed values and do not echo them back. | open |
| P10 | Live commands are synchronous Tauri commands (main thread) waiting on the session lock: `vj_launch`, `vj_preview`, crossfader, and `timecode_in_status` (polled every 30 ms, opens devices on retry). | `src-tauri/src/vj_commands/launch.rs`, `commands.rs:667`, `timecode_in.rs:62-111` | Done: the commands are `async` and run on the blocking pool; the window already sends them one after another, so their order holds. | done |

## 2. Missing features

| Id | Feature | Today | Note | Status |
| --- | --- | --- | --- | --- |
| F1 | Quantized launch: start a clip or column on the next beat, bar or N bars. | Every launch starts immediately (`xhape-video/src/grid.rs:148-155`). | Uses the existing BPM clock and Link. | done (#238) |
| F2 | Full transform: rotation, anchor point and crop on clips; a transform on layers. | Clips had fit, scale and position only. | The clip and layer inspectors edit position, proportional and per-axis scale, rotation and anchor. Clips also crop each edge. The renderer applies the layer transform after the clip transform. | done ([#240](https://github.com/Blad3Mak3r/xhape/pull/240)) |
| F3 | Toggle trigger and "ignore column launch" per clip. | Triggers are Normal and Piano (`vj/layer.rs:294`). | | open |
| F4 | Fade or transition per clip. | Transitions are per layer only. | | open |
| F5 | Parameter envelopes: one-shot and timeline curves with keyframes. | LFO and audio modulation only. | | open |
| F6 | More audio analysis bands (FFT). | Low, mid, high and level. | | open |
| F7 | Effect solo and a dry/wet amount for a stack. | Previously, effects only had individual bypass. | Solo restricts playback to the soloed effects in that stack. Clip, layer, group and composition stacks each have a dry/wet control. | done (this PR) |
| F8 | Mask layer, and a layer used as the source of another (router). | Previously, masking was available through blend modes only. | A layer can use another as its visual source or luminance mask. Route-only layers remain available as inputs, and the project rejects circular references. | done (this PR) |
| F9 | Mesh/bezier warping and edge blending with an overlap zone and gamma. | Four-corner keystone and a soft edge to black. | Large. | open |
| F10 | DMX output and pixel mapping (Art-Net out). | Art-Net is an input for mapping only. | Large. | open |
| F11 | Clip triggering from timecode (LTC/MTC). | Timecode in is display only; `vj.clock` is stored and never read. | | open |
| F12 | Media browser search, favourites and preview on hover. | Filter All/Video/Image only (`src/vj/BrowserPanels.tsx`). | Search by name and filter by type and favorites together. Favorites are saved with the project. Hover or Tab focus previews media silently in the browser. | done (#251) |
| F13 | Image sequences as clips. | Not supported. | | open |
| F14 | Nested groups, moving a group, modulating a group. | Not supported (`docs/vj-mode.md:187`). | | open |
| F15 | Random play direction for a clip. | Forward, reverse, pause. | | open |
| F16 | Controller preset library. | APC40 / APC mini colours only. | | open |
| F17 | Graph Editor macros and subgraphs. | Nodes can be grouped into subgraphs, and a subgraph saved as a macro that is inserted as linked copies and updated everywhere. | Subgraphs group nodes of a flat patch; macros are linked copies kept in the project library. | done ([#249](https://github.com/Blad3Mak3r/xhape/pull/249)) |
| F18 | Shared media library across VJ projects. | Link or drop folders into the library and browse by folder, name, type, or favorites. | Keep favorites across projects and add assets to a project when dropped onto the grid. Show scan and import status, and mark offline folders and files. | done ([#252](https://github.com/Blad3Mak3r/xhape/pull/252)) |
| F19 | Project video output and portable presets. | Display assignments were shared by every show and could open a video window from the launcher. | Save routes and window modes in the project. Export and import the composition and screen setup independently. | done (this PR) |

## 3. Performance

| Id | Issue | Evidence | Status |
| --- | --- | --- | --- |
| R1 | Full-frame copies per decoded frame (software path: pack + `last` clone; DXV: three copies of each packet). | `xhape-video/src/decode.rs:358,378,458,474,657-663`, `dxv.rs:131` | open |
| R2 | Each output `Screen` and offscreen renderer owns a device, queue and upload cache; the same source frame can be uploaded repeatedly. | `xhape-render/src/lib.rs` (`Screen`, `target`, `new`, `offscreen`, `start`, `upload`), `video_output/window.rs`, `monitor_gpu.rs`, `vj_record.rs` | open: share a GPU context and source texture cache per compatible adapter; see R9 for sharing the rendered composition. |
| R3 | BC/YUV decoded on the CPU, with a new allocation per frame, when the GPU lacks BC textures. | `xhape-render/src/lib.rs:803-843` | open |
| R4 | Every VJ edit sends the whole project three times over IPC and clones and validates it; the play watcher clones the whole grid every 33 ms; each fader preview rebuilds the audio mix. | `src/vj/store.ts:105`, `commands.rs:568-582,667-678`, `session/mod.rs:123-130`, `vj_commands/beat.rs:49`, `play.rs:19-25` | done (this PR): edits skip the project when the backend holds it and the answer is not synced back; readers share one grid per revision; look-only previews skip the audio mix. Per-edit clone + validate kept (a refused edit must leave the document). |
| R5 | UI polls: timecode in every 30 ms, modulated values at 30 Hz, meters at 15 Hz. Use push channels like play state. | `src/vj/timecodeIn.ts:18`, `store.ts:330-356`, `CompositionBar.tsx:278-300` | done (this PR) |
| R6 | React re-renders: the clip transport strip redraws ~20×/s (subscribes to a changing object); every cell subscribes to the whole thumbnails map and no cell is memoised. | `src/vj/Transport.tsx:65`, `Cell.tsx:34` | done (this PR) |
| R7 | Legacy embedded media (format < 16) is copied whole to disk under the session lock on first use, from the render path. | `xhape-project/src/session/assets.rs:51-59` | open |
| R8 | No end-to-end frame budget or GPU pass timing baseline to identify the actual bottleneck. | `video_output/trace.rs`, `video_output/render.rs`, `xhape-render/src/lib.rs`, `capture.rs` | open: instrument and benchmark first; see acceptance gates below. |
| R9 | Each output draws its own GPU composition even when the CPU-side grid snapshot is shared. Offscreen monitors and recording can also recompose. | `video_output/grid.rs` (`SharedFrame`, `grid_frame`), `video_output/render.rs` (`Render::step`), `xhape-render/src/lib.rs` (`Screen::draw`), `capture.rs` | open: compose once per compatible adapter, composition scope and tick; reuse the GPU result for output-specific mapping, previews and recording. Depends on R2. |
| R10 | Hardware-decoded frames are transferred back to CPU-accessible memory before texture upload. NV12/P010 reduces traffic but does not remove this round trip. | `xhape-video/src/decode.rs` (`av_hwframe_transfer_data`), `xhape-render/src/lib.rs` (`upload`), `yuv.rs` | open: investigate native GPU frame import and zero-copy per platform; retain current transfer/upload fallback. |
| R11 | Live monitors render offscreen, read RGBA back to CPU, package it for Tauri IPC and draw it in the webview. This can compete with the stage output and UI. | `video_output/monitor_gpu.rs`, `xhape-render/src/capture.rs`, `src/vj/store.ts` (`bindFrames`) | open: reuse the compositor's matching textures, cap preview work to visible demand, reduce readback/copies and investigate native presentation without replacing React. |
| R12 | YUV conversion submits a separate command buffer per newly uploaded YUV frame, before the final composition submit. | `xhape-render/src/yuv.rs` (`Converter::convert`), `xhape-render/src/lib.rs` (`upload`, `stage`, `draw`), `capture.rs` | open: batch conversions into the frame encoder with independent parameter ranges and correct resource ordering. |
| R13 | FIFO with desired maximum frame latency 1 may constrain CPU/GPU overlap on some drivers. | `xhape-render/src/lib.rs` (`Screen::start`, `SurfaceConfiguration`) | open: A/B test FIFO latency 1 vs 2 (and 3 only if justified); retain 1 unless measured frame pacing improves within the show latency budget. |
| R14 | Texture/resource churn, redundant passes and pipeline compilation can increase CPU time, VRAM and first-use stalls. | `xhape-render/src/lib.rs` (`upload`, `stage`), `compose.rs`, `compose/targets.rs`, `graph_passes.rs` | open: profile allocations, binds and passes before changing; reuse compatible resources, bound caches and prewarm known pipelines off the live path. |

### GPU performance implementation notes

- **R8 — baseline and diagnostics.** Measure decode/transfer, upload, grid/lock wait, CPU encoding/submission,
  GPU YUV conversion, layer/group/composition effects, mapping, readback, IPC/preview delivery and presentation.
  Use optional wgpu timestamp queries where supported, asynchronous result collection and CPU timers otherwise.
  Report median/P95/P99 frame times, missed refreshes, achieved FPS, launch-to-visible latency, CPU/GPU load,
  peak RAM/VRAM, uploads/bytes, submits and compositions per tick. No blocking GPU waits or logging on the
  real-time paths; publish bounded counters to the existing log lane under AGENTS.md.
- **R2 + R9 — shared GPU resources and compositor.** Split device/queue ownership, source textures, composition
  and surface-specific presentation. Keep a context per compatible adapter/backend (not a global device across
  unrelated GPUs), key uploads by source/frame/format and preserve texture lifetime until consumers finish.
  A tick owns a canonical composition texture and the required intermediate layer/group textures. Present each
  surface with its own slices, masks, transforms, output colour and test cards. A composition monitor can sample
  the same result; layer/group monitors must sample the matching scope, and an independent clip preview or
  recorder with a different clock, size, colour or history must retain a separate path. Advance feedback/history
  once per logical composition tick, not once per output. Never let a slow, hidden, disconnected or differently
  refreshed surface block other outputs; use bounded buffering, latest completed frames and independent
  presentation scheduling. Recover device loss and surface loss independently where possible; preserve the
  multi-adapter and existing GL fallback paths.
- **R10 — hardware interop.** Start with a measured Windows D3D11VA-to-D3D12 feasibility spike (the postponed
  route), including adapter identity, shared handles, plane sampling, synchronisation and decoder surface
  lifetimes. Evaluate VA-API/DMA-BUF-to-Vulkan on Linux and VideoToolbox/IOSurface-to-Metal on macOS only where
  the APIs and drivers support it. Use wgpu HAL/native APIs only at a small audited boundary; keep wgpu as the
  compositor and preserve the portable NV12/P010/RGBA upload path. A GPU-to-GPU copy that avoids CPU readback
  is a useful intermediate result but must not be labelled zero-copy. Verify colour range, matrix, bit depth,
  alpha, seeking, transitions, decoder fallback and device recovery. Do not introduce a Vulkan-only engine
  or Vulkan Video dependency without a separate owner decision.
- **R11 — editor monitors.** Retain Tauri and React, existing binary channels, acknowledgement/backpressure,
  hidden-window suspension and CPU fallback. Reuse matching completed textures and scale on GPU before
  readback; use panel physical size and a bounded preview refresh budget, avoid needless readbacks when
  nothing changes (including time-dependent generators and modulation), coalesce stale frames and avoid
  extra CPU allocations/copies. Profile Canvas presentation and UI interactions with monitors on/off.
  Investigate a native child surface or platform texture bridge only as an optional feasibility spike with
  DPI, clipping, focus, docking, visibility and cross-platform tests; keep the existing monitor path until
  equivalent behaviour is demonstrated. Do not revive the rejected Workers/OffscreenCanvas approach.
- **R12 — YUV submission batching.** Encode uploads/conversions and composition in dependency order, with
  per-conversion uniform offsets or buffers (the current converter shares a parameter buffer).
  Test mixed colour matrices, NV12/P010, multiple clips, graphs, transitions and recording; measure submits
  and timing rather than assuming one submission is universally fastest.
- **R13 + R14 — frame pacing and resources.** Compare FIFO settings on the same display and workload,
  retaining tear-free output and measuring launch-to-photon/clock synchronisation where possible.
  Reuse textures/bind groups/staging buffers only with correct lifetimes; keep high-precision composition
  and colour behaviour unless visual equivalence is validated. Bound cache memory, avoid compiling pipelines
  or allocating large resources during live launch where practicable, and do not trade stage reliability
  for peak throughput. Coordinate with R1/R3 rather than duplicating their CPU-copy/fallback work.

### GPU performance acceptance gates

Use reproducible release-build runs on the real desktop application, with the same project, media, effects,
resolution, refresh rate, driver and adapter for before/after comparisons. Record OS, GPU, backend, driver,
codec, decode path and commit. Establish the baseline before optimising; report actual results, not estimates.

| Scenario | Coverage |
| --- | --- |
| Playback | 1, 4 and 8 simultaneous clips at 1080p and 4K, 30/60 FPS media where supported; H.264, HEVC and HAP/HAP Alpha; software and hardware decode paths. |
| Outputs | One and multiple mapped outputs, same and mixed refresh rates, monitors on/off, recording on/off; include a distinct layer/group/clip preview and a feedback effect. |
| Interaction | Launch/eject, seek, faders, transitions, MIDI gestures, deck changes, scrolling, docking and resizing while output plays; verify undo and no stale project echo (P9). |
| Resilience | Resize, hotplug, slow/minimised output, unsupported texture format, device/surface recovery, decoder fallback; run a sustained representative show (at least 30 minutes). |
| Platforms | Windows and Linux first, discrete and integrated GPUs; preserve macOS/Metal build and test paths where available. Include DX12/Vulkan and the existing GL fallback where supported. |

For a declared 60 Hz reference workload, target a 16.67 ms frame budget and report P95/P99 frame time and missed
refreshes, not only average FPS. For other refresh rates use their actual budget. Set a reference workload and
acceptable launch/presentation latency from R8 before judging subsequent changes; a throughput improvement must
not introduce material latency, visual/audio regressions, unbounded memory or loss of output reliability.
Compare output pixels (with suitable tolerance), mapping, alpha, colour and feedback against the existing renderer.
Run applicable workspace checks and real-app tests under AGENTS.md. Hardware-only measurements are manual,
not mandatory GPU/device requirements for CI. Mark items done only with evidence and the implementing PR.

## 4. UX, accessibility and language

| Id | Issue | Evidence | Status |
| --- | --- | --- | --- |
| U1 | Mapping labels built in English in the UI (`Key`, `Note`, `CC`, `ch`, `Pitch bend`, `DMX`, modifiers) and parsed again; `aria-label="Crossfader"`; dialog filter `"Xhape mappings"`. Breaks the i18n rule. | `src/vj/mapTarget.ts:22-46`, `MapLayer.tsx:62-65`, `DeckPanel.tsx:83`, `mapFile.ts:13` | open |
| U2 | Keyboard: cells are not focusable or launchable unless folded; group launch buttons are pointer-only; the crossfader slider has no keys; one-letter buttons are announced as the letter. | `src/vj/Cell.tsx:89-123`, `DeckPanel.tsx:78-97,199` | open |
| U3 | Logic in the UI that belongs in the backend: video state derived from four stores, on-air clips joined by spaces and split again, duplicated limits. | `src/vj/VideoThumb.tsx:14-23`, `BrowserPanels.tsx:39-41`, `LayerHeader.tsx:28`, `Transport.tsx:19-20` | open |
| U4 | Small hit targets (9–16 px), MIDI/OSC/DMX lamps read "off" while loading, `NO_VIDEOS` redeclared in 6 files, `menus.ts`/`store.ts` mix concerns. | `src/vj/styles/clip-transport.css:29`, `MapLayer.tsx:131`, `shared.ts:6` | open |

Deleting clips, layers, columns and decks without confirmation is kept as is: every delete enters undo.

## 5. Robustness against files and network

| Id | Issue | Evidence | Status |
| --- | --- | --- | --- |
| S1 | `Session::update` stores the window's project without validation; `preview_vj` does not validate either. | `xhape-project/src/session/lifecycle.rs:235-258`, `edits.rs:340-358` | open |
| S2 | `project.json`, preview entries and `.xhapemap` files are read with no size cap. | `xhape-project/src/archive/read.rs:30,147,205`, `src-tauri/src/commands.rs:628,646` | open |
| S3 | No rate limit on OSC/Art-Net/MIDI input; one OSC datagram can carry thousands of messages; Art-Net keeps every universe it sees. | `src-tauri/src/control/open.rs:75`, `xhape-engine/src/control/osc.rs:15-19`, `artnet.rs:82-93` | open |
| S4 | OSC subscriptions reply to the sender's IP on a port the sender picks (reflection on an open network). OSC is off by default. | `src-tauri/src/osc_api.rs:412-430` | open |
| S5 | The DXV LZF decoder does not bound its output. | `xhape-video/src/dxv.rs:138-166` | open |
| S6 | The recorder's audio queue has no bound. | `xhape-video/src/record.rs:156-158` | open |
| S7 | `caps.formats[0]` / `caps.alpha_modes[0]` can panic and end an output thread silently. | `xhape-render/src/lib.rs:336,345` | open |
| S8 | A panic on a decode thread freezes the clip with no report. | `xhape-video/src/player.rs:137` | open |

## 6. Tests and docs

| Id | Issue | Status |
| --- | --- | --- |
| T1 | No tests for the `edit`/`preview`/`played` routing of `src/vj/store.ts` (what enters undo), `VjRunner` in `vj_control.rs` beyond gestures, `vj_link.rs`, `timecode_in.rs`, `vj_audio.rs`, `osc_api.rs`. | open |
| T2 | `docs/video.md:210-211` says clip sound is not played yet; stale. | done (this PR) |
| T3 | Graph shared-parameter edits cannot be undone but do mark the project unsaved (`src/vj/store.ts:106`); undocumented. | open |

## Order of work

1. Stability: P1 + P2, P3, P4, P5, P7.
2. Live: P8 (owner decision first), P9, P10, R4, R5.
3. Features: F1, F2, F3 + F4.
4. UI: U1, R6, U2.
5. GPU performance (owner-approved follow-up): R8 first to establish the baseline, then R13 and R12 as bounded experiments; R1/R3 and R14 where profiling supports them. R2 before R9, then R11; investigate R10 independently after R8 and integrate against the shared context. Keep R1–R3, R7 and P9 coordinated with this work; do not redo completed P2/R4/R5/R6. Break the work into independently measurable PRs and retain fallbacks.
6. Then S1–S8, T1–T3 and the large features (F5, F9, F10, F11, F12).
