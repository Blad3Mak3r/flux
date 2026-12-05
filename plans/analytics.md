# Analytics and anonymous telemetry plan

Plan agreed on 2026-12-02 (code read only). It covers two things: counting downloads, and anonymous, opt-in usage
telemetry from the app. Every agent (Claude Code, Codex) and every contributor follows it.

## Rules for working from this plan

- Work in the order of the phases below unless the owner picks other items. Name the item ids (`A1`, `A4`…) in the
  branch description, the commits' body and the PR.
- Re-check the evidence first: file references were true on 2026-12-02 and may have moved.
- When an item lands, set its **Status** to `done (#PR)`; when the owner drops it, `dropped` with one line of why.
  Add new items at the end with the next free id.
- **Nothing leaves the machine without consent.** Telemetry is off until the user says yes; the sending code (A4–A6)
  never ships in a release without the consent UI (A7) and the privacy page (A8).
- The telemetry thread must never affect a show: no logging from it (count in an atomic, let the `xhape-log` lane
  write it), no retries, no blocking of the UI, the engine or app exit.
- Everything in AGENTS.md still applies (backend owns the logic, i18n in English and Spanish, DESIGN.md, git rules).

## Starting point

| Area | Today | Consequence |
| --- | --- | --- |
| Updater | `tauri-plugin-updater` reads `latest.json` from GitHub Releases, only when About opens (`src/components/AboutDialog.tsx`) | Cannot count active users; the app needs its own telemetry. |
| Website | Astro in `site/`, GitHub Pages (`.github/workflows/pages.yml`); download buttons point to `releases/latest` | Static: no server-side counting. Count with Umami in the browser and with GitHub. |
| Releases | Windows (NSIS), Linux (deb, rpm, AppImage), no macOS | GitHub keeps a cumulative `download_count` per asset. |
| Preferences | `preferences.json` in the app data folder (`src-tauri/src/preferences/`), edited through `Change` | Consent and the install id live here, like `snapshotMedia`. |
| First run | None: launcher, welcome, editor on every start | The consent question goes on the welcome window. |
| Mode | `ProjectMode` = `timeline` (CUE) or `vj` | Sent as `cue` or `vj`. |
| Network | Updater (GitHub) and voices (ElevenLabs) | Telemetry is the third outbound call. |
| Privacy text | None | A privacy page is needed for the app and the website. |

## Architecture

- One Umami instance with two websites: **xhape.app** (website) and **Xhape App** (the application).
- Umami Cloud to start (check EU data region and accept its DPA); self-hosting on an EU server stays possible. The
  endpoint and website ids are build-time configuration, so moving is a two-value change.
- New crate `xhape-telemetry` (no Tauri): its own thread, an in-memory queue of at most 100 events (new ones are dropped
  when full), `POST /api/send` with a 5 s timeout and no retries. A failure drops the batch and bumps an atomic counter.
  The crate is not started at all until the user has consented.
- Only the consent decision, the install id and at most one pending session summary are written to disk.
- Install id: a random UUID v4 stored in preferences; turning telemetry off deletes it; "New id" replaces it.

## Event catalogue

Common properties on every event: `version`, `os` (windows, linux), `arch`, `locale` (en, es). Umami's `url` is a fixed
path per mode (`/app/cue`, `/app/vj`).

| Event | When | Own properties |
| --- | --- | --- |
| `app_start` | Once per launch | none |
| `project_open` | A project is opened or created | `mode` (cue, vj), `new` (bool) |
| `session_end` | App closes | `minutes` bucket (<15, 15–60, 1–4 h, >4 h) |
| `outputs_used` | App closes, session summary | counts: `ltc`, `mtc`, `midi_clock`, `osc`, `dmx`, `video_outputs`, `link` |
| `vj_summary` | App closes, if VJ was used | layer count, clips launched (bucket), effect/generator type names used |
| `update_installed` | First launch after an update | `from` (previous version) |
| `crash_detected` | Launch after an unexpected exit | none |

Closing events are sent at the next launch when there was no network at exit, so exit is never delayed.

**Never sent:** project or media names and paths, audio/MIDI/video device names, OSC destinations or IPs, cue or note
text, generated voices, log contents.

## Privacy (GDPR, ePrivacy, LSSI)

- Opt-in: storing and reading an install id for analytics is not strictly necessary (ePrivacy art. 5(3), LSSI art.
  22.2), and the id is pseudonymous personal data (GDPR, consent under art. 6(1)(a)). Withdrawing is as easy as giving.
- A public page `docs/privacy.md` (with a sidebar entry in `docs/.vitepress/config.mts`) lists the exact events, the
  controller and contact, where data is stored, retention (12 months proposed) and how to exercise rights.
- The website uses Umami without cookies or browser storage; it still needs a privacy notice.

## Consent UI

- Welcome window, only while the decision is unset: a 420 px square dialog (DESIGN.md dialogs), title "Help improve
  Xhape?", three lines on what is and is not sent, a link to the privacy page, and two equal neutral buttons ("No,
  thanks" / "Yes, send anonymous data"). No phosphor push, never vermilion. Esc or close = no for this session; ask
  again at most twice.
- Preferences > Application > General, "Privacy" section: a 16 px checkbox with its state printed, the short install
  id, a "New id" button and the privacy link.
- Code: `Preferences.telemetry: Option<bool>` (`None` = not asked) and `telemetry_id`, `Change::Telemetry { on }` and
  `Change::TelemetryResetId`, following `snapshotMedia`. Strings in `src/i18n/en/setup.ts` and `src/i18n/es/setup.ts`.

## Items

| Id | Phase | Work | Estimate | Status |
| --- | --- | --- | --- | --- |
| A1 | 1. Website | Umami script in `site/` and a `download` event with the OS on the three download buttons | 2 h | open |
| A2 | 1. Website | Daily workflow that stores `download_count` per version and OS as a JSON history | 2–3 h | open |
| A3 | 1. Website | Website privacy notice | 1 h | open |
| A4 | 2. Engine | `xhape-telemetry` crate: thread, queue, `/api/send`, failure counter, tests without network | 1 day | open |
| A5 | 2. Engine | Preferences `telemetry` and `telemetry_id`, changes and commands | 2–3 h | open |
| A6 | 2. Engine | Wire the catalogue events; session summary at exit, sent next launch if offline | 1 day | open |
| A7 | 3. Consent | Welcome dialog and Preferences Privacy section, English and Spanish | 1 day | open |
| A8 | 3. Consent | `docs/privacy.md` with the event table and a sidebar entry | 2 h | open |
| A9 | 4. Review | After a month of data, drop unused events and build the Umami dashboard | 2 h | open |
| A10 | Optional | `xhape.app/download/<os>` counting redirect on a Cloudflare Worker (needs DNS on Cloudflare) | half a day | open (needs decision) |

Phase 1 is independent and can ship now. Phases 2 and 3 ship in the same release.

## Open questions for the owner

- Umami Cloud or self-hosted? Proposed: Cloud if it offers an EU region, otherwise an EU server.
- Controller name and contact e-mail for the privacy page.
- Send VJ effect and generator type names? Proposed: yes (they are Xhape's catalogue names, not user data).
- Keep `crash_detected`? Proposed: yes, a count only.
- Ask again after a dismissed dialog? Proposed: at most twice.
- A10 now or later? Proposed: later, if Umami on the website is not enough.
- Retention in Umami: proposed 12 months.
