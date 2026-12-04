# Public site: landing page and docs

The public site is published to GitHub Pages from one workflow, `.github/workflows/pages.yml`:

| URL | Source | Built with |
| --- | --- | --- |
| `https://xhape.app/` | `site/` | Astro, static HTML with bundled CSS and JavaScript. |
| `https://xhape.app/docs/` | `docs/` | VitePress, from the guides in this folder. |

Astro uses base /; VitePress uses /docs/. Each has isolated dependencies and builds independently.
One assembly publishes the documentation under the landing's docs path. The Xhape website link in the docs returns
to the landing on the same origin. This guide and the release/process documents stay excluded from the docs site.

## Publishing

The workflow runs when site/, docs/, the root package version or the assembly script change on main, or by hand
from Actions > Pages > Run workflow. It installs each site's isolated dependencies and runs npm run pages:build:
Astro and VitePress build first, then scripts/assemble-pages.mjs combines their outputs in _site/ (docs under
_site/docs/). Assembly validates landing resource paths and creates .nojekyll for the _astro/ assets. Once per
repository: **Settings > Pages > Build and deployment > Source: GitHub Actions**.

The CI Public site job tests assembly and builds both sites on every pull request. VitePress fails on dead links
and on pages Vue cannot parse.

## The landing page (`site/`)

The landing introduces the two project types. CUE covers timeline editing and cue operation in Live. VJ covers
launching clips and mixing visuals on the fly. Each section links to its corresponding guide in the docs site.

| File | Holds |
| --- | --- |
| `site/src/pages/index.astro` | The page and English strings, including the mode sections, download links and the inline signal path diagram. |
| `site/src/styles/site.css` | The landing layout, dark palette, grid background and screenshot frames. |
| `site/src/scripts/site.js` | Spanish translations, the EN/ES selector, the CUE/VJ image comparison and the demo clock. |
| `site/src/platform.js` | The stable download URLs and `detectPlatform`, shared by both pages and their scripts. |
| `site/src/components/` | `GetButtons.astro` (the download buttons the landing adapts to the visitor's system) and `OsSprite.astro` (the OS icons as an SVG sprite). |
| `site/src/pages/downloads.astro` | The downloads page: static links to the stable names, no API call. |
| `site/public/img/` | Xhape screenshots and the Xhape symbol. The video guide uses copies of some screenshots in `docs/screenshots/`. |
| `site/public/fonts/` | Archivo (variable, latin), self-hosted, with its OFL licence. |

The three version labels read the root package.json at build time. scripts/set-version.mjs updates that source
with the other app versions; no separate landing version needs synchronizing.

The version is read when the site is built, so the site is redeployed after each release: pushes made with
`GITHUB_TOKEN` do not trigger `pages.yml`, so the release workflow dispatches it as its last step. The download buttons
use the system detected from the user agent (Windows, Debian-like or Fedora-like Linux, macOS, else a single link to
/downloads); macOS has no build, so it shows a note.

The CUE/VJ comparison panel starts inclined by 20 degrees and turns face-on as it enters the viewport. Scroll moves
the whole frame; the existing divider still compares the screenshots by mouse, touch and keyboard. It does not
switch modes automatically. The frame is flat without JavaScript or when reduced motion is requested. Scroll and
resize events schedule at most one animation frame, with panel work skipped while offscreen. The header narrows
after scrolling and keeps the existing mobile navigation, language and download controls. The current near-black
landing, Archivo headline, grid, CUE/VJ copy, real screenshots and their provenance remain the visual authority.

- Check product claims against the README and the guides. The browser timecode demo and signal path diagram explain
  the CUE clock. Screenshots show Xhape running sample shows.
- Every visible string has an English default in the HTML and a Spanish entry in `site/src/scripts/site.js`, keyed by `data-i18n`.
  Add both when adding text.
- If the site moves to a custom domain, update the `og:url` and `og:image` addresses in `site/src/pages/index.astro` and `base` in
  the docs config.

## The docs site (`docs/`)

VitePress lives inside `docs/` as its own npm package (`docs/package.json`), so the app's dependencies and lockfile are
untouched. The markdown stays in `docs/*.md`, which is also what the README links to.

| File | Holds |
| --- | --- |
| `docs/.vitepress/config.mts` | Title, `base`, the dark-only setting, the excluded files, the nav and the sidebar. |
| `docs/.vitepress/theme/custom.css` | The desktop Bench Instrument tokens mapped onto VitePress. |
| `docs/index.md` | The docs home. |
| `docs/public/` | The logo and the Archivo font. |

To add a guide: write `docs/<name>.md` starting with a `# Title`, link it from `docs/index.md` and add it to the sidebar
in the config. Link other guides with a relative `other.md` link; VitePress turns it into the site address.

## Screenshots

The CUE screenshots show the desktop app (`npm run tauri dev`) running the sample show *Summer tour*. It has two
timelines (Opening and Anthem) in a setlist, audio and video tracks, operator notes, MIDI Show Control and OSC cues,
and two projector screens blended with a soft edge, one with a mask. The song and abstract visuals were generated
for the sample show.

They are taken at twice the pixel density (on Linux, `GDK_SCALE=2`, with the editor at 1440 × 900 points, so 2880 ×
1800 pixels) and saved as JPEG at full size plus a half-size copy for `srcset` (the mapping editor is cropped to the
Preferences dialog, 1560 pixels wide; the output windows are captured at their own size and put side by side).
The VJ screenshots use the sample VJ show *Club night*, built only from generators (no media), with the same
density; the test card is the 1600 × 1000 top-left of a 1920 × 1080 LED wall output window with two slices and the
Xhape symbol as the slice logo. Audio ran through a dummy JACK server, so the clock and meters behave as on stage.
Use sample media you can redistribute and match the pixel density when adding a screenshot.

| File | Shows |
| --- | --- |
| `edit-*.jpg` | The Edit view while playing. Also the `og:image`. |
| `live-*.jpg` | Live with the setlist prepared. |
| `outputs-*.jpg` | Two projector windows side by side. |
| `mapping-*.jpg` | Preferences > Outputs > Video with a slice selected. |
| `vj-test-card.webp` | VJ LED slice test output. A WebP copy of `docs/screenshots/test-card-led.png`. |
| `vj-workspace.webp` | The VJ workspace playing *Club night*, resized to 1920 × 1200 and converted to WebP. |

## Preview locally

Install the isolated packages with npm --prefix site ci and npm --prefix docs ci.

- Run npm run site:dev for the Astro development server.
- Run npm run docs:dev for VitePress.
- Run npm run pages:build for the production builds and combined artifact.
- Run npm run site:preview for the built landing page.

Astro's URLs live at the root; VitePress uses /docs/. The default landing preview serves only site/dist/.
To inspect the assembled site with its documentation, run Astro preview from site/ with --outDir ../_site.
Both the documentation home and clean guide URLs such as /docs/setlists must work on direct navigation.
