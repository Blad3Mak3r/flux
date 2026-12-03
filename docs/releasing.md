# Releasing and automatic updates

Xhape is published as a GitHub Release of [Blad3Mak3r/xhape](https://github.com/Blad3Mak3r/xhape). The installed app
checks that Release for a newer version and can install it (About Xhape > Check for updates).

## One-time setup

The updater only installs files signed with the project's key. The public half is in `src-tauri/tauri.conf.json`
(`plugins.updater.pubkey`); the private half is a repository secret.

1. If you need a new key pair: `npm run tauri signer generate -- -w ~/.tauri/xhape.key`. Put the printed public key in
   `plugins.updater.pubkey`. Never commit the private key. **Losing it, or replacing it, means installed apps can no longer
   update to new releases.**
2. In the repository, Settings > Secrets and variables > Actions, add:
   - `TAURI_SIGNING_PRIVATE_KEY`: the content of the private key file.
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: its password (an empty secret if the key has none).
3. The release workflow pushes the version commit to `main` with the workflow token, so `main` must allow that (no
   branch protection that requires a pull request for everyone, or an exception for GitHub Actions). The workflow also
   needs Settings > Actions > General > Workflow permissions set to *Read and write*.

## Publishing a version

Actions > **Release** > Run workflow (from `main`):

| Input | |
| --- | --- |
| `version` | `X.Y.Z`, newer than the current one. Nothing else is accepted: no `v` prefix, no `-beta.1`. |
| `store` | Submits the MSIX to the Microsoft Store once published (see below). Off by default. |
| `prerelease` | Marks the Release as a pre-release. The updater endpoint is `releases/latest`, which ignores those, so no installed app is offered it. |

The workflow then:

1. **Prepare**: runs `node scripts/set-version.mjs <version>`, which writes the version into `package.json`,
   `package-lock.json`, `src-tauri/tauri.conf.json`, the Cargo manifests of the app and its crates, `src-tauri/Cargo.lock`,
   the README (the Astro landing imports the root package version at build time), and commits it to `release/vX.Y.Z`. `main` is not touched yet.
2. **Build** on Windows and Linux, from that commit, into a *draft* Release. The Windows job also packs the MSIX and attaches it.
3. **Publish**: when both builds worked, moves `main` to the version commit, publishes the Release (this creates the tag
   `vX.Y.Z`) and deletes `release/vX.Y.Z`.
4. **Store** (only with the `store` input): submits the MSIX to the Microsoft Store, see below.

If a build fails, `main` is as it was. Fix the cause and run the workflow again with the same version: the branch is
replaced and the draft Release is reused. If `main` got new commits while the builds ran, `publish` refuses to move it;
run the workflow again to build on top of them.

`node scripts/set-version.mjs --check` prints the current version, or lists the files that disagree.

## What the Release holds

File names are the ones Tauri gives them, so the exact spelling can differ.

| File | For |
| --- | --- |
| `Xhape_<version>_x64-setup.exe` | Windows installer (NSIS). |
| `Xhape_<version>_x64.msix` | The Microsoft Store package: unsigned, for Partner Center. It cannot be installed by double-click. |
| `Xhape_<version>_amd64.deb`, `Xhape-<version>-1.x86_64.rpm` | Linux packages. |
| `Xhape_<version>_amd64.AppImage` | Linux, portable. |
| `*.sig` | Signatures of the files the updater downloads. |
| `latest.json` | What the app reads: the newest version and, per platform, the file to download and its signature. |

The Windows installer's sidebar and header pictures are `src-tauri/installer/nsis-*.bmp`, drawn by `python3 branding/installer/nsis-images.py`.

## How each platform updates

- **Windows**: downloads the installer and runs it in passive mode (a progress bar, no questions), then Xhape restarts.
- **Windows, Microsoft Store**: only through the Store, which updates the app when it is closed. The About window says so.
- **Linux AppImage**: replaces the AppImage in place, then Xhape restarts.
- **Linux DEB / RPM**: Tauri cannot update these. Install the new package with the system's package manager.
- **macOS**: not built yet.

The app refuses to install while the transport is playing, so an update cannot cut the timecode in the middle of a show.

The Linux build runs on `ubuntu-24.04` (pinned), so its binaries need glibc 2.39 or newer, and the deb/rpm FFmpeg
dependency names in `tauri.conf.json` match that image. Moving to a newer image means updating those names (the
workflow's check step stops otherwise). To support older distributions, pin an older Ubuntu in `release.yml`, once the
audio crates are checked to build there.

## Microsoft Store

Xhape is also an MSIX package in the Microsoft Store (free product, x64). It holds the same `xhape.exe` as the NSIS
installer, is updated only by the Store, and is built by `scripts/msix.mjs` from `src-tauri/msix/AppxManifest.xml.in`.
The plan is [plans/microsoft-store.md](../plans/microsoft-store.md).

### One-time setup

1. `src-tauri/msix/identity.json` holds the values of Partner Center > Product identity: `name` (`BladeMaker.Xhape`),
   `publisher` (`CN=E163EF0C-8D20-43D9-A75C-AF59A2A5A868`), `publisherDisplayName` and the Store id `storeId`
   (`9NLR6P4MWB2S`). They must match Partner Center exactly; a mismatch is the usual reason for a rejection.
2. Make the **first submission by hand**: upload the `.msix` of a Release in Partner Center and fill in the listing.
3. To submit automatically, create an Entra ID app registration, give it the **Manager** role in Partner Center
   (Account settings > Users), create a client secret, and add these repository secrets: `AZURE_AD_TENANT_ID`,
   `AZURE_AD_APPLICATION_CLIENT_ID`, `AZURE_AD_APPLICATION_SECRET` and `SELLER_ID`.

### What a release does

- **Every release** attaches `Xhape_<version>_x64.msix` to the Release. It is unsigned (the Store signs it), so it is
  only for uploading to Partner Center by hand. Use this path whenever the automatic submission is off.
- **With the `store` input on**, the `store` job runs after `publish`: it installs `msstore`, runs `msstore reconfigure`
  with the four secrets and `msstore publish <msix> -id <storeId>`. The version must be higher than the last submission.

### WebView2

An MSIX cannot install WebView2, so the package carries the **Fixed Version** runtime in a `WebView2/` folder and the app
uses it only when packaged (otherwise it uses the system's). `src-tauri/msix/webview2.json` pins it with `version`, `url`
and `sha256`. To pin one, download the x64 Fixed Version `.cab` from Microsoft's WebView2 page, host it at a stable https
URL and fill in the three fields (the SHA-256 of the cab). `scripts/msix.mjs` downloads it once into its out folder,
checks the hash, and expands it with `expand.exe` (Windows only); `--webview2-cab <path>` uses a local cab instead.
With an empty `url` the script warns and the package relies on the system WebView2. Xhape then owns WebView2's security
updates for the Store build, so bump the pin regularly.

### Testing a package locally

An unsigned MSIX does not install. Build one with `node scripts/msix.mjs` (after `npm run tauri build`), sign it with a
self-signed certificate whose subject equals the manifest `Publisher`
(`New-SelfSignedCertificate -Type Custom -Subject "CN=E163EF0C-8D20-43D9-A75C-AF59A2A5A868" -KeyUsage DigitalSignature -CertStoreLocation Cert:\CurrentUser\My -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")`,
trust it in `Cert:\LocalMachine\TrustedPeople`, then `signtool sign /fd SHA256 /sha1 <thumbprint> <file>.msix` and
`Add-AppxPackage`), or run the staged folder with identity through `winapp run`.
`node scripts/msix.mjs --dry-run` renders and stages the package on any system, without makeappx.

The Store build keeps its data in the package's private folder, so it shares no settings with the NSIS install, and the
`.xhape` association goes to the last one installed.
