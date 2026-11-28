# Public site: landing page and docs

The public site is published to GitHub Pages from one workflow, `.github/workflows/pages.yml`:

| URL | Source | Built with |
| --- | --- | --- |
| `https://blad3mak3r.github.io/flux/` | `site/` | Astro, static HTML with bundled CSS and JavaScript. |
| `https://blad3mak3r.github.io/flux/docs/` | `docs/` | VitePress, from the guides in this folder. |

Astro uses `base: "/flux/"`; VitePress uses `base: "/flux/docs/"`. They build independently and share one deployment,
with the documentation under the landing's `docs/` path. The documentation's FLUX website navigation link returns to
the landing on the same origin. This file, `releasing.md` and `superpowers/` are excluded from the docs site (`srcExclude` in
`docs/.vitepress/config.mts`).

## Publishing

The workflow runs when `site/`, `docs/`, the root package version or the assembly script change on `main`, or by hand
from Actions > Pages > Run workflow. It installs each site's isolated dependencies and runs `npm run pages:build`:
Astro and VitePress build first, then `scripts/assemble-pages.mjs` combines their outputs in `_site/` (docs under
`_site/docs/`). The assembly checks landing resource paths and creates `.nojekyll` for the `_astro/` assets. Once per
repository: **Settings > Pages > Build and deployment > Source: GitHub Actions**.

The CI `Public site` job tests the assembly and builds both sites on every pull request. VitePress fails on a dead link or on a page Vue cannot parse (a bare
`<placeholder>` outside backticks is read as a tag).

## The landing page (`site/`)

| File | Holds |
| --- | --- |
| `site/src/pages/index.astro` | The static page, in English. Imports the app version at build time and prefixes public asset links with Astro's base. |
| `site/src/styles/site.css` | The Bench Instrument look from [DESIGN.md](https://github.com/Blad3Mak3r/flux/blob/main/DESIGN.md), dark only. Astro processes and minifies it. |
| `site/src/scripts/site.js` | The EN/ES selector (Spanish strings live here), section index, demo clock and scroll interaction. Astro bundles and minifies it. |
| `site/public/img/` | The real screenshots, each at full and half size, and the F symbol. The video guide uses copies in `docs/screenshots/`. |
| `site/public/fonts/` | Archivo (variable, latin), self-hosted, with its OFL licence. |
| `site/astro.config.mjs` | Static output, canonical site, `/flux/` base and HTML compression. |

The three version labels read `package.json` during the Astro build. `scripts/set-version.mjs` updates that source
with the other app versions; no separate landing version needs synchronizing.

The hero's real Edit screenshot starts inclined by 20 degrees and turns face-on as it enters the viewport. It follows
scroll position in either direction; it never swaps modes or slides between screenshots. Only scroll/resize events
schedule a frame, and the panel is flat without JavaScript or when reduced motion is requested. The header compacts
after scrolling, retaining Docs, GitHub, language and download controls on mobile. The existing dark instrument
palette, square rules, typography and sample clock remain the visual authority.

- The page makes no claim the README or the docs do not make. Not built yet: Art-Net cues, chasing an external
  timecode, macOS builds.
- Fig. 1 (the demo clock) and Fig. 2 (the signal path) are drawn for the page and say so. Fig. 3 (Edit), Fig. 4 (Live),
  Fig. 5 (two projector outputs) and Fig. 6 (the mapping editor) are real screenshots of the app running a sample show,
  taken at twice the pixel density (see Screenshots below).
- Every visible string has an English default in the Astro page and a Spanish entry in `site/src/scripts/site.js`, keyed by `data-i18n`.
  Add both when adding text.
- If the site moves to a custom domain, update Astro's `site`/`base`, the Open Graph URLs, VitePress's base and the
  assembly resource check's `/flux/` prefix together.

## The docs site (`docs/`)

VitePress lives inside `docs/` as its own npm package (`docs/package.json`), so the app's dependencies and lockfile are
untouched. The markdown stays in `docs/*.md`, which is also what the README links to.

| File | Holds |
| --- | --- |
| `docs/.vitepress/config.mts` | Title, `base`, the dark-only setting, the excluded files, the nav and the sidebar. |
| `docs/.vitepress/theme/custom.css` | The Bench Instrument tokens (same values as the landing CSS) mapped onto VitePress. |
| `docs/index.md` | The docs home. |
| `docs/public/` | The logo and the Archivo font. |

To add a guide: write `docs/<name>.md` starting with a `# Title`, link it from `docs/index.md` and add it to the sidebar
in the config. Link other guides with a relative `other.md` link; VitePress turns it into the site address.

## Screenshots

The screenshots on the page and in the docs are of the real app (`npm run tauri dev`) running one sample show, *Summer
tour*: two timelines (Opening and Anthem) in a setlist, an audio track, a video track, operator notes, MIDI Show
Control and OSC cues, and two projector screens blended with a soft edge, one with a mask. Its media is generated (a
synthesised song and abstract visuals), so it carries no third-party content.

They are taken at twice the pixel density (on Linux, `GDK_SCALE=2`, with the editor at 1440 × 900 points, so 2880 ×
1800 pixels) and saved as JPEG at full size plus a half-size copy for `srcset` (the mapping editor is cropped to the
Preferences dialog, 1560 pixels wide; the output windows are captured at their own size and put side by side).
Keep a new screenshot to the same show and density, so the page reads as one set.

| File | Shows |
| --- | --- |
| `edit-*.jpg` | Fig. 3, the Edit view while playing. Also the `og:image`. |
| `live-*.jpg` | Fig. 4, Live with the setlist prepared. |
| `outputs-*.jpg` | Fig. 5, the two projector windows side by side. |
| `mapping-*.jpg` | Fig. 6, Preferences > Outputs > Video with a slice selected. |

## Preview locally

```bash
# Install the isolated website packages once
npm --prefix site ci
npm --prefix docs ci

# Landing page with Astro's development server
npm run site:dev

# Documentation with VitePress
npm run docs:dev

# Production build and assembly of both sites
npm run pages:build

# Preview the built landing page
npm run site:preview
```

Astro prints its development and preview URLs (both end in `/flux/`); VitePress prints the `/flux/docs/` URL. The
landing preview serves only `site/dist/`. To verify cross-site navigation, serve `_site/` mounted at `/flux/` with a
static server that resolves clean documentation URLs such as `/flux/docs/setlists` to `docs/setlists.html`.
