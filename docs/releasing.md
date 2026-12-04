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
| `prerelease` | Marks the Release as a pre-release. The updater endpoint is `releases/latest`, which ignores those, so no installed app is offered it. |

The workflow then:

1. **Prepare**: runs `node scripts/set-version.mjs <version>`, which writes the version into `package.json`,
   `package-lock.json`, `src-tauri/tauri.conf.json`, the Cargo manifests of the app and its crates, `src-tauri/Cargo.lock`,
   the README (the Astro landing imports the root package version at build time), and commits it to `release/vX.Y.Z`. `main` is not touched yet.
2. **Build** on Windows and Linux, from that commit, into a *draft* Release.
3. **Publish**: when both builds worked, moves `main` to the version commit, publishes the Release (this creates the tag
   `vX.Y.Z`) and deletes `release/vX.Y.Z`.

If a build fails, `main` is as it was. Fix the cause and run the workflow again with the same version: the branch is
replaced and the draft Release is reused. If `main` got new commits while the builds ran, `publish` refuses to move it;
run the workflow again to build on top of them.

`node scripts/set-version.mjs --check` prints the current version, or lists the files that disagree.

## What the Release holds

File names are the ones Tauri gives them, so the exact spelling can differ.

| File | For |
| --- | --- |
| `Xhape_<version>_x64-setup.exe` | Windows installer (NSIS). |
| `Xhape_<version>_amd64.deb`, `Xhape-<version>-1.x86_64.rpm` | Linux packages. |
| `Xhape_<version>_amd64.AppImage` | Linux, portable. |
| `*.sig` | Signatures of the files the updater downloads. |
| `latest.json` | What the app reads: the newest version and, per platform, the file to download and its signature. |

New releases also contain copies named `Xhape-Windows-x64-setup.exe`, `Xhape-Linux-x86_64.AppImage`,
`Xhape-Linux-amd64.deb` and `Xhape-Linux-x86_64.rpm`. The website links to these names under `releases/latest/download/`, which
GitHub always resolves to the newest release, so it never calls the API. The version it shows is the root `package.json` one;
because a push made with `GITHUB_TOKEN` does not trigger workflows, the `publish` job ends by dispatching `pages.yml`
(`gh workflow run`) to redeploy the site. The updater continues to use the original versioned files and their signatures.

The Windows installer's sidebar and header pictures are `src-tauri/installer/nsis-*.bmp`, drawn by `python3 branding/installer/nsis-images.py`.

## How each platform updates

- **Windows**: downloads the installer and runs it in passive mode (a progress bar, no questions), then Xhape restarts.
- **Linux AppImage**: replaces the AppImage in place, then Xhape restarts.
- **Linux DEB / RPM**: Tauri cannot update these. Install the new package with the system's package manager.
- **macOS**: not built yet.

The app refuses to install while the transport is playing, so an update cannot cut the timecode in the middle of a show.

The Linux build runs on `ubuntu-24.04` (pinned), so its binaries need glibc 2.39 or newer, and the deb/rpm FFmpeg
dependency names in `tauri.conf.json` match that image. Moving to a newer image means updating those names (the
workflow's check step stops otherwise). To support older distributions, pin an older Ubuntu in `release.yml`, once the
audio crates are checked to build there.
