# Xhape

Desktop application to build timecode tracks from songs, events and cues. It is a hybrid: QLab's cue / show-control
model with a REAPER-style timeline and track interface, in a modern look.

## Scope

- Supports both **MTC** (MIDI Timecode) and **LTC** (Linear/audio Timecode).
- Devices are user-selectable: audio interfaces (LTC and project audio) and MIDI interfaces/ports (MTC).
- Xhape is the **master clock and only generates** timecode (LTC out through audio, MTC out through MIDI). Chasing an
  external timecode (input) is out of scope for now. Xhape can be **remote controlled** (MIDI controllers, OSC) to start,
  stop and move its own clock; that is not chasing. See [docs/remote-control.md](docs/remote-control.md).

## Views

The timeline has two views, switched with the EDIT | LIVE control (Ctrl+1 / Ctrl+2): **Edit** is the editor, and
**Live** runs the show on stage, read-only apart from going to a cue. The backend owns everything Live shows: it derives
the cues from the project and computes their state and countdowns (`src-tauri/crates/xhape-engine/src/cues.rs`), and the UI
(`src/live/`) only draws it. See [docs/timecode-signals.md](docs/timecode-signals.md).

## Project file format

Projects use the `.xhape` extension: a **zip container** holding:

- `project.json` — the full project description: one or more **timelines** (each with its own tracks, audio and notes,
  frame rate and start offset), the audio assets they share, and the output configuration (MTC/LTC settings, device
  preferences, OSC destinations). Tracks are audio, notes, **MIDI** (timed messages to a port) or **OSC** (timed
  messages to a destination). Only one timeline plays at a time. The backend owns the timeline operations (add, rename, remove,
  select the active one, set its timecode); the UI only shows the project it answers with.
- Media (audio, video, images) is **linked by path**, not bundled: a video can be several GB. Each asset has an optional `link` (absolute path plus a path relative to the project file); missing media is *offline*, never an error. Projects from before format 16, and generated speech, keep their media embedded under `audio/` and `video/`. **File > Media…** lists, relinks, searches and collects it (`xhape-project/src/media.rs`).

The full spec (layout, fields, versioning, device-name hints) is in [docs/project-format.md](docs/project-format.md); the
code is `src-tauri/crates/xhape-project/`.

## Logging and diagnostics

The backend writes a rotating `xhape.log` in the app's log folder and the Help menu opens that folder or exports a zip
with the logs and a report of the system and devices. Use `log::info!`/`warn!`/`error!` for events, and **never log
from an audio callback or `xhape-audio`/`xhape-ltc`/`xhape-click`/`xhape-mtc`/`xhape-midi`/`xhape-osc`/`xhape-video`/`xhape-render`/`xhape-text`/`xhape-capture`**: count in an atomic and let the `xhape-log`
lane write it. See [docs/diagnostics.md](docs/diagnostics.md).

## Stack

- Rust + Tauri v2 for the backend (`src-tauri/`), a Cargo workspace (see below).
- React + TypeScript for the UI (`src/`).

## Responsibilities: backend vs frontend

**The Rust backend does all the logic and every complex operation; the frontend only shows state and information.**

- Backend: validation, editing operations (add/move/remove/split/retarget), ordering, derived data (cues, labels'
  notation, countdowns), timing, device and network access, file formats. It answers with the resulting state.
- Frontend: renders what the backend sends, forwards the user's intent (a click, a typed value, a drag end) and
  translates words through `src/i18n`. No parsing, sorting, validation rules, scheduling or other processing beyond
  formatting for display.
- A new operation is a backend command that takes the project, applies the change and returns the new state, which the
  UI shows with the `apply` action (so it enters the undo history). Follow `timeline_*`, `clip_edit` and `cue_edit`.

## Backend workspace (`src-tauri/`)

`src-tauri/Cargo.toml` is the app crate (Tauri glue: commands, windows, diagnostics, recents) and the workspace root.
The logic lives in `src-tauri/crates/`, none of which depends on Tauri:

| Crate | Holds |
| --- | --- |
| `xhape-core` | `FrameRate`, `Timecode`, the sample `Clock`, `ENGINE_RATE`. |
| `xhape-project` | The `.xhape` model, archive, migrations, the editing `Session` and its operations. |
| `xhape-audio` | Decoding, waveform peaks, tempo detection. |
| `xhape-engine` | Transport, LTC/MTC, mixer, cues, outputs, device lookup, cue firing (MIDI/OSC). |
| `xhape-video` | Video files through FFmpeg: probing, frame-exact decoding on a thread, timecode-to-frame mapping. |
| `xhape-render` | The GPU (wgpu) drawing of video frames on the output window. |
| `xhape-text` | Fonts (`fontdb`, a bundled fallback) and the CPU rasterising of text blocks (`ab_glyph`), for the Text Block generator. |
| `xhape-link` | The Ableton Link session of the VJ beat clock (`rusty_link`, built with CMake and libclang), and the pure mapping of its tempo and phase. |
| `xhape-capture` | Live video inputs (cameras, capture cards) through FFmpeg's libavdevice: listing devices and a thread that keeps the newest picture, for the Live input generator. |
| `xhape-hardware` | Sampling of the computer load (CPU, memory, GPU) shown beside the VJ output; a counter a platform cannot report stays absent. |
| `xhape-svg` | SVG files as pictures: parsed once and rasterised as vectors at whatever size they are drawn (`resvg`). |
| `xhape-voice` | The blocking client of the speech provider that generates voices, called on a worker thread. |

New heavy or native dependencies (e.g. video) go in a crate of their own. The app crate only wires commands to them.

This is the standard Tauri v2 layout, scaffolded from `create-tauri-app` (`react-ts` template, npm). The UI follows
the "Bench Instrument" design recorded in `PRODUCT.md` and `DESIGN.md`; read them before UI work. Every user-facing
string goes through `src/i18n` (English default, Spanish second), never hard-coded.

## Skills

Installed in `.agents/skills/` (locked in `skills-lock.json`) and linked into `.claude/skills/`. Use them whenever
the task matches:

| Skill | Use it for |
| --- | --- |
| `ponytail` | Any coding task: the smallest change that fully solves it. |
| `impeccable` | Any UI work (design, critique, polish, layout, motion). Create `PRODUCT.md` with `init` and `DESIGN.md` with `document` when it asks for them. |
| `rust-best-practices` | Writing or reviewing Rust code. |
| `vercel-react-best-practices` | Writing or reviewing React code. Ignore Next.js-only advice: this is a Tauri SPA, not Next.js. |
| `find-skills` | Discovering and installing further skills. |

## Agents

In Claude Code, work is split by model:

| Role | Model | Does |
| --- | --- | --- |
| Lead (the main session) | Opus 5.5 (`claude-opus-5-5`) | Thinks: understands the request, reads the plan out of the code, decides the design, splits the work, reviews what comes back and talks to the user. It does not write the code itself. |
| `coder` (`.claude/agents/coder.md`) | Sonnet 5.5 (`claude-sonnet-5-5`) | Writes and changes code, tests and docs from the lead's precise brief, and runs the checks. |
| `reader` (`.claude/agents/reader.md`) | Haiku 5.5 (`claude-haiku-5-5`) | Reads files: finds where something lives, summarises files, answers questions about the code. Read-only. |

In Codex, `reader` (`.codex/agents/reader.toml`) and `git-operator`
(`.codex/agents/git-operator.toml`) use `gpt-6-luna`. The main session is the lead;
`coder` inherits its model unless explicitly configured otherwise. The delegation
rules below apply to both clients; Codex uses its own agent definitions.

The lead hands file reading to `reader` and code writing to `coder`, giving each the context it needs (files, the
decided design, the rules of this file), and passes these rules on to any agent it starts.

- `git-operator` (`.claude/agents/git-operator.md`) performs every git write operation and all pull request work.
  The main session does not commit, push, branch, merge or open PRs itself: it delegates, giving the intent (what
  changed and why), the branch/PR, and whether pushing or opening a PR is wanted.
- The `impeccable-*` agents are driven by the `impeccable` skill.

For Codex and ChatGPT Work, use the same roles with the following model choices when delegating:

| Role | Model |
| --- | --- |
| `reader`, `git-operator`, and straightforward `impeccable` documentation | `gpt-6-luna` |
| `coder` and complex reviews | `gpt-6.2-sol` |

In hosted sessions, specify the model explicitly when spawning a subagent. These choices guide delegation in
Codex and ChatGPT Work; the Claude agent definitions continue to select their own Claude models.

## Plans

Agreed work plans live in `plans/`, one file per area. Before working on an area that has a plan, read it and follow
its rules, ids and order; when an item lands or is dropped, update its status in the same pull request.

- VJ mode: [plans/vj-improvements.md](plans/vj-improvements.md).
- Microsoft Store (MSIX) and the updater channels: [plans/microsoft-store.md](plans/microsoft-store.md).

A plan describes features by what Xhape does or lacks, never by comparison with another product.

## Conventions

- English for code, comments, docs, commit messages and PR text.
- CSS uses modern syntax: native nesting with an explicit `&` (never reorder the cascade or change a specificity to nest), oklch colours, logical properties for spacing and sides (`margin-inline`, `padding-block`), `inset` shorthands and range media queries (`width <= 1100px`). Vite's Lightning CSS lowers it for the webview floor (Safari 16 / Chrome 111) declared in `vite.config.ts`; `npm run lint:css` enforces it.
- Every VJ effect, generator and blend mode is documented in `docs/vj-*.md`, under a heading ending in its serde name in backticks; a test (`xhape-project/tests/docs.rs`) enforces it.
- Commands (npm, run from the repo root unless noted):
  - `npm install` — install frontend dependencies.
  - `npm run tauri dev` — run the desktop app with hot reload.
  - `npm run tauri build` — production bundle.
  - `npm run typecheck` — TypeScript check (`tsc --noEmit`).
  - `npm test` — frontend unit tests (`node --test`, no dependencies).
  - `npm run lint:css` — Stylelint on every stylesheet (`.stylelintrc.json`).
  - `npm --prefix docs ci`, then `npm run docs:dev` / `npm run docs:build` — the docs site (VitePress, its own package in
    `docs/`). A new user-facing guide in `docs/` needs a sidebar entry in `docs/.vitepress/config.mts`; the CI `Docs`
    job fails on a dead link. See [docs/landing-page.md](docs/landing-page.md).
  - `cargo fmt --all --check`, `cargo clippy --workspace --all-targets`, `cargo test --workspace` — from `src-tauri/`.
- **CI** (`.github/workflows/ci.yml`) runs on every pull request and on `main`: the frontend checks and build on Linux,
  `cargo fmt` on Linux, `cargo clippy -- -D warnings` and `cargo test` on Linux, Windows and macOS, and a debug
  `tauri build` on the same three. Run the same commands locally first, with `-D warnings` on clippy, since CI fails on any warning. Tests must
  not need audio or MIDI hardware: a runner has none.
- **Releases** (`.github/workflows/release.yml`) are run by hand with a version `X.Y.Z`. `scripts/set-version.mjs` writes it into
  every file that carries it (`package*.json`, `tauri.conf.json`, the Cargo manifests and `Cargo.lock`, the README), so never
  edit a version by hand: run `node scripts/set-version.mjs --check` to see whether they agree. The app updates itself from the
  `latest.json` the workflow uploads to the GitHub Release (`src-tauri/src/updater/`; the Store build is updated by the Store). Each release also attaches an unsigned Microsoft Store MSIX (`scripts/msix.mjs`), and the optional `store` input submits it. See [docs/releasing.md](docs/releasing.md).

## Testing the application

The correct way to test Xhape is to run the real desktop app with `npm run tauri dev` and drive that window. The UI
depends on the Rust backend (cues, show state, transport, devices, project files), so it only behaves truthfully
inside Tauri.

- Do not use the Vite dev server (`npm run dev`) in a browser as a test environment. Without Tauri's IPC the backend
  state is missing, so any state injected into the stores or any stubbed IPC is synthetic and can hide or invent bugs.
- If a synthetic fixture is ever used for a quick visual look, say so explicitly in the report and never present it as
  verification of the app; it does not replace a run in `npm run tauri dev`.
- Stop the dev process you started (the `tauri dev` process and its Vite server) when you finish, and do not leave
  stray dev servers running.
- `npm run typecheck`, `npm test`, `npm run build` and the Rust checks above remain required, but they do not replace
  running the app.

## Git workflow

This section is authoritative; `git-operator` follows it.

- **No AI attribution, ever.** No mention of AI, Claude, Codex or any assistant in commits or PRs: no
  `Co-Authored-By:` trailers, no "Generated with ..." footers. This overrides default commit/PR templates.
- **English only** for commit messages, branch names, PR titles and PR descriptions.
- **Never commit or push directly to `main`.** Work on a branch and open a PR.
  - Bootstrap exception: the repository has no commits yet, so the very first scaffold commit may go straight to
    `main` when the user asks for it. Everything after that goes through branches and PRs.
- **Branch names** are `<type>/<short-description>` in lowercase kebab-case, with `<type>` one of `feature`, `fix`,
  `docs`, `chore`, `refactor`, `test`, `perf`, `build`, `ci`, `hotfix` (e.g. `feature/ltc-generator`).
- **Commits** use Conventional-Commit-like subjects: `feat`, `fix`, `docs`, `chore`, `refactor`, `test`, `perf`,
  `build`, `ci`, with an optional scope, imperative mood, lowercase, no trailing period, at most 72 characters
  (e.g. `feat(timeline): add snap-to-grid for cue blocks`). Add a short body (why, not what) when it is not
  self-explanatory.
- **Commit incrementally**: one logical change per commit, not one big commit at the end.
- **Stage explicitly** with `git add <paths>`, never `git add -A` / `git add .`. Never commit
  `.claude/settings.local.json`, `.env*`, credentials, or build output (`src-tauri/target/`, `dist/`,
  `node_modules/`).
- **Pull requests**: open one when the work is ready (base `main`). Title in the same style as commit subjects;
  body with **Summary**, **Changes** and **Validation** (exactly which checks were run and which were not, and why).
  Do not enable auto-merge unless asked.
- **Never use bare `git stash` / `git stash pop`** (the stash is shared across worktrees); prefer a temporary WIP
  commit.
- **No destructive commands** (`reset --hard`, `clean -f`, `checkout .`, `branch -D`, `push --force`) unless
  explicitly requested. When a force push is needed, use `--force-with-lease`, never on `main`.
- **Never skip hooks or signing** (`--no-verify`, `--no-gpg-sign`) unless explicitly told to.
- **Tags and releases** only when explicitly requested; never move or delete an existing tag.
