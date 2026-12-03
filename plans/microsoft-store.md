# Microsoft Store distribution plan (MSIX)

Plan written on 2026-12-03 from the code at `main` (v0.5.0); the owner's answers of the same day are folded in. Xhape is published today
as an NSIS installer on GitHub Releases that updates itself through `tauri-plugin-updater`. This plan adds a second
Windows channel: an **MSIX package in the Microsoft Store**, which is updated **only by the Store**.

## Rules for working from this plan

- Work in the [order of work](#order-of-work). Name the item ids (`S1`, `S2`…) in the branch, the commits' body and the PR.
- When an item lands, set its **Status** to `done (#PR)`; when the owner drops it, `dropped` with one line of why.
- Re-check the evidence first: file references were true on 2026-12-03.
- Everything in AGENTS.md still applies: the backend decides (the window only shows the channel and the state it is
  given), every string through `src/i18n` (English and Spanish), native dependencies in a crate of their own, no logging
  from the crates AGENTS.md lists.

## Decisions taken in this plan

| Topic | Decision |
| --- | --- |
| Channels | Two Windows channels from the same release run: **NSIS** (GitHub Releases, Tauri updater, as today) and **MSIX** (Microsoft Store, Store updater). Linux is unchanged. |
| Product type | Partner Center **MSIX** product, **free** (the submission is already prepared as such). Not the "EXE or MSI" product type, which only links to an installer hosted elsewhere. |
| Identity | Name `BladeMaker.Xhape`, Publisher `CN=E163EF0C-8D20-43D9-A75C-AF59A2A5A868`, Publisher display name `BladeMaker`, Store id `9NLR6P4MWB2S` (Partner Center > Product identity). |
| Architectures | x64 only for now. |
| Binary | The MSIX holds the **same `xhape.exe`** the NSIS build produces. No second compile. |
| Which updater runs | Chosen **at runtime, once at startup, from package identity**: a process with package identity is the Store build and uses the Store updater; without identity it uses the Tauri updater. A packaged process never builds the Tauri updater plugin, so the Store build cannot self-update through GitHub even by mistake. |
| Packaging tool | `makeappx.exe` from the Windows SDK (already on `windows-latest`), from a manifest template in the repo. `winapp` CLI only as an optional local tool (`winapp run` to debug with identity). |
| Signing | The Store signs the package. CI builds it unsigned and attaches it to every GitHub Release, so it can be uploaded to Partner Center by hand when the automatic submission does not run. An unsigned MSIX cannot be installed by double-click; a self-signed certificate is used only to install test packages locally. |
| Data folder | Default MSIX file-system virtualisation stays on: `%APPDATA%\app.xhape.desktop` is redirected into the package's private folder, so uninstalling removes it and the NSIS and Store installs do not share settings. The places that show a folder to the user are fixed to open the real path (S8). |

## Architecture: the updater abstraction

```
src-tauri/src/updater/
  mod.rs        UpdateChannel, the UpdateSource trait, the Updater enum, the three commands
  github.rs     GithubUpdater: today's update_commands.rs, behind the trait
  store.rs      StoreUpdater: thin wrapper over xhape-store (cfg(windows))
src-tauri/crates/xhape-store/   (new, no Tauri)
  identity.rs   has_package_identity(), package_family_name()
  updates.rs    check(), install(hwnd, progress), can_install_silently()
```

- `xhape-store` holds every `windows`-crate call (`Win32_Storage_Packaging_Appx` for `GetCurrentPackageFullName`,
  `Services_Store`, `Foundation`, `Win32_UI_Shell` for `IInitializeWithWindow`). On other platforms it compiles to
  `has_package_identity() == false` and nothing else, so the app crate needs no `cfg` sprinkled around. Use the `windows`
  version already in `Cargo.lock` (0.61 or 0.62, whichever Tauri pulls) to avoid a third copy.
- The trait, in the app crate:

  ```rust
  pub trait UpdateSource {
      fn channel(&self) -> UpdateChannel;                       // Github | Store
      async fn check(&self, app: &AppHandle) -> Result<Option<Available>, UpdateError>;
      async fn install(&self, app: &AppHandle) -> Result<(), UpdateError>;
  }
  pub struct Available { pub version: String, pub mandatory: bool }
  pub enum Updater { Github(GithubUpdater), Store(StoreUpdater), None }
  ```

  Dispatch through the enum (`async fn` in traits is not object-safe, and there are only two backends). `Updater::None`
  covers Linux DEB/RPM, a sideloaded MSIX and `tauri dev`, where nothing can update the app.
- Selection in `lib.rs`: `let updater = Updater::detect();` before the builder. Only `Updater::Github` adds
  `.plugin(tauri_plugin_updater::Builder::new().build())`; the plugin line moves inside that branch.
- Commands (replace `update_check` / `update_install`, same error codes `updatePlaying` / `updateNothingPending`):
  - `update_channel() -> "github" | "store" | "none"`, for the window to word itself.
  - `update_check() -> Option<{ version, mandatory }>`.
  - `update_install()`: refuses while the transport plays, as today, for **both** backends.
  - Progress as an event `update://progress` with `0.0..=1.0` (Tauri: bytes/total; Store: `PackageDownloadProgress`).
- `StoreUpdater` details:
  - `StoreContext::GetDefault()`, then **`IInitializeWithWindow::Initialize(main window HWND)`** before any `Request*`
    call: a desktop (Win32) process has no CoreWindow, and the Store dialog fails without an owner window.
  - Check: `GetAppAndOptionalStorePackageUpdatesAsync()`; keep the list in a `PendingUpdate` like today. The version shown
    is the package version of the update (`X.Y.Z.0` shown as `X.Y.Z`). `mandatory` is `StorePackageUpdate.Mandatory`,
    which Windows does not enforce: Xhape only shows it, it never installs on its own in the middle of a show.
  - Install: `RequestDownloadAndInstallStorePackageUpdatesAsync(updates)` (the Store shows its own consent). Before it, call
    `RegisterApplicationRestart` so Windows relaunches Xhape after it closes the app to replace the package. Map
    `StorePackageUpdateState` (`Completed`, `Canceled`, `ErrorLowBattery`, `ErrorWiFiRecommended`, `OtherError`…) to error
    codes the window translates.
  - Silent install (`TrySilentDownloadAndInstallStorePackageUpdatesAsync`) is not used: it closes the app with no warning.
- The Tauri backend stays exactly as it is today, moved behind the trait.

## Frontend (About Xhape > Updates)

- `updateApi.ts` gains `updateChannel()` and the progress listener; `AboutDialog.tsx` asks the channel once.
- **github**: as today, plus a determinate progress bar from `update://progress`.
- **store**: status line "Updates come from the Microsoft Store"; "Check for updates" and "Install" as today. Install says
  the Store will ask for confirmation and Xhape will restart. A mandatory update is labelled as such. "Release notes" opens
  the GitHub Release as today; a second link "Open in Microsoft Store" opens `ms-windows-store://pdp/?productid=9NLR6P4MWB2S`.
- **none**: "This installation cannot update itself" (DEB/RPM: use the package manager; sideloaded MSIX).
- New i18n keys in `en.ts` and `es.ts` for every string above.

## The MSIX package

### Manifest (`src-tauri/msix/AppxManifest.xml.in`)

- `Identity Name`, `Publisher` (`CN=…`) and `PublisherDisplayName`: copied **exactly** from Partner Center > Product
  identity (see Decisions). They are not secret and live in `src-tauri/msix/identity.json` with the Store id. A mismatch
  is the most common rejection.
- `Version`: `X.Y.Z.0`, filled in by `scripts/msix.mjs` at build time from the version in `tauri.conf.json`. The
  Store requires the fourth part to be `0` and every submission to be higher than the last.
- `TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0"`.
- `Application Executable="xhape.exe" EntryPoint="Windows.FullTrustApplication"`, display name `Xhape`, the
  `Square44x44Logo` / `Square150x150Logo` / `StoreLogo` already generated in `src-tauri/icons/`.
- Capabilities:
  - `rescap:runFullTrust` (restricted; Partner Center asks why: "desktop app, Win32 audio/MIDI/GPU").
  - `DeviceCapability webcam` (Live input generator, `xhape-capture`) and `microphone` (audio inputs), so Windows privacy
    settings list Xhape and do not block them.
  - Network capabilities are not enforced for full-trust processes; declare `internetClient` and
    `privateNetworkClientServer` anyway so the Store listing states the network use (OSC, Ableton Link, voices, updates).
- Extensions:
  - `uap:FileTypeAssociation Name="xhape"` with `.xhape` (`application/x-xhape`, the same as `bundle.fileAssociations`).
    Windows passes the path as the first argument, which `windows::PendingOpen::from_args` already reads.
  - `desktop2:FirewallRules` for `xhape.exe`, UDP inbound on the private profile: the OSC server and Ableton Link
    otherwise trigger the firewall prompt on stage.

### Layout

Staged from `src-tauri/target/release/`: `xhape.exe`, the FFmpeg DLLs and `ffmpeg/LICENSE.txt` (the same list as
`tauri.windows.conf.json` `bundle.resources`), the logos, the manifest. `scripts/msix.mjs` renders the manifest, stages the
folder and runs `makeappx pack /d <stage> /p Xhape_<version>_x64.msix /o`. The list of files is read from
`tauri.windows.conf.json`, so a new DLL added there reaches both installers.

### Gotchas checked against the code

| Topic | What happens in MSIX | Action |
| --- | --- | --- |
| WebView2 | An MSIX cannot run Tauri's WebView2 bootstrapper or offline installer (`webviewInstallMode` only affects the NSIS/MSI installers), and the manifest's `win32dependencies:ExternalDependency` on WebView2 is honoured only by App Installer, not by the Store. | S11: ship the WebView2 **Fixed Version** runtime inside the MSIX and point the webview at it when packaged. |
| App data | `app_data_dir()` / `app_log_dir()` / `dirs` (used before Tauri in `graphics.rs:apply_early`) all see the same redirected folder, so the app is consistent. Explorer, outside the package, sees the real path, where the files are not. | S8: "Open log folder" (`diagnostics/mod.rs:95`) and any other "show in folder" of app data open `%LOCALAPPDATA%\Packages\<family name>\LocalCache\Roaming\app.xhape.desktop\…` when packaged. Recordings already default to the Videos folder (`vj_record.rs`), not app data. |
| ASIO | cpal reads the ASIO drivers' COM registration from HKLM; a full-trust package sees the real registry for reads. | Test with a real ASIO device (S10). |
| FFmpeg DLLs | Loaded from the executable's folder, inside the package. | None. |
| Credential Manager (`keyring`) | Works in packaged apps; entries are per user, shared with the NSIS install. | None. |
| Child processes | None are spawned at runtime (`current_exe` only appears in a test). | None. |
| Both installs side by side | Allowed: different install folders and data. The `.xhape` association goes to the last one installed. | Document in `docs/releasing.md` and the install guide. |
| Store auto-update | The Store updates closed apps in the background by default; it never replaces a running one. | Document for operators: pause Store updates before a tour if they want a fixed version. |
| Privacy policy | Required by the Store for apps that use the network. | Link `docs/privacy.md` (analytics plan) or a short page on xhape.app before submitting. |

## CI and release

- `release.yml`, Windows job, after `tauri-action`: `node scripts/msix.mjs` (makeappx is on the runner's Windows SDK),
  then `gh release upload` the `Xhape_<version>_x64.msix` to the draft Release, on **every** release, whether or not the
  Store submission runs. The Release text says it is the Microsoft Store package (unsigned, for Partner Center), so it is
  not taken for a third installer.
- Store submission, optional and gated by a new input `store` (default `false`) in a job `store` that runs after `publish`:
  `microsoft/microsoft-store-apppublisher` action, `msstore reconfigure` with the secrets `AZURE_AD_TENANT_ID`,
  `AZURE_AD_APPLICATION_CLIENT_ID`, `AZURE_AD_APPLICATION_SECRET`, `SELLER_ID`, then
  `msstore publish Xhape_<v>_x64.msix -id <Store product id>`. The submission is optional: when the input is off (the default, and always for the first
  submission), the `.msix` on the Release is uploaded to Partner Center by hand. Requirements for the automatic one: the
  first submission already made by hand, an Entra app registration with the Manager role, and a free product (Xhape is).
- `latest.json` keeps only the NSIS entry (`updaterJsonPreferNsis: true`); the MSIX never appears in it.
- `docs/releasing.md`: a "Microsoft Store" section with the one-time setup (identity, secrets, Entra app) and the flow.

## Testing

- Local, with identity: `winapp run <stage>` or a self-signed certificate whose subject equals the manifest `Publisher`,
  then `Add-AppxPackage`. Checks: the updater channel reads `store` (check finds nothing: only Store installs are offered
  updates), `.xhape` double-click opens, OSC/Link pass the firewall, camera and ASIO work, "Open log folder" shows the logs.
- Windows App Certification Kit on the `.msix` before each first submission of a capability change.
- The Store updater end to end needs a Store install: publish to a **private package flight** (Partner Center), install
  from the Store, publish a higher flight, then check and install from About.
- Unit tests stay hardware- and Store-free: channel selection and the mapping of states to error codes are pure functions.

## Items

| Id | Item | Depends on | Status |
| --- | --- | --- | --- |
| S1 | `xhape-store` crate: package identity detection (all platforms, false outside Windows packages). | | done (this PR) |
| S2 | Updater abstraction: `updater/` module, `UpdateSource`, `Updater::detect()`, GitHub backend moved behind it, plugin registered only for that channel, `update_channel` command, progress event. No behaviour change for NSIS. | S1 | done (this PR) |
| S3 | Store backend: `StoreContext` check and install with `IInitializeWithWindow`, `RegisterApplicationRestart`, state-to-code mapping. | S1, S2 | done (this PR) |
| S4 | About dialog: channel-specific wording, progress bar, mandatory label, Store link; en/es strings. | S2 (S3 for the Store texts) | done (this PR) |
| S5 | Manifest template, `identity.json`, `scripts/msix.mjs` (render, stage, makeappx). | | done (this PR) |
| S6 | `release.yml`: build the MSIX on the Windows job and attach it to every GitHub Release. | S5 | done (this PR) |
| S7 | `release.yml`: optional `store` job with `msstore publish`; `docs/releasing.md` section. | S6 | done (this PR) |
| S8 | Open-folder actions resolve the real path when packaged (logs first). | S1 | done (this PR) |
| S9 | Firewall rules, webcam/microphone capabilities, `.xhape` association in the manifest. | S5 | done (this PR) |
| S11 | WebView2 Fixed Version runtime in the MSIX: a pinned cab (URL + SHA-256 in `src-tauri/msix/webview2.json`) expanded by `scripts/msix.mjs` into `WebView2/`; at startup, before any webview exists (`graphics.rs` `apply_early`), a packaged process with that folder sets `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` unless already set. Same binary as NSIS. Adds ~180–250 MB; a new WebView2 reaches users as a Store update, so the pin is bumped regularly. | S1, S5 | partly done (this PR): packaging and startup switch; the cab is not pinned yet in `webview2.json` |
| S10 | Manual test pass on Windows (local package) and a Store flight update. | all | open |

## Order of work

1. **S1 + S2** in one PR: refactor with no visible change; NSIS keeps updating as today.
2. **S5 + S9 + S8 + S11**: a local MSIX that installs and runs correctly, with its own WebView2.
3. **S3 + S4**: the Store updater and its UI.
4. **S6 + S7**: CI and the automated submission.
5. **S10**, then the first real submission from Partner Center with the CI-built package.
