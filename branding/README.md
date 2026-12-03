# Xhape brand kit

Every brand asset lives here: the symbol, the wordmark, the lockups, the app icon, the installer art and the social
preview. Vector files are the source; the PNGs in `png/` are previews for quick reference and for tools that do not
take SVG. All lettering in the SVGs is converted to paths, so no file needs a font installed.

## Name

- Write **Xhape** in running text, UI and docs.
- **XHAPE** (all caps) appears only in the wordmark.
- Add ™ after the name in marketing material until the trademark is granted.

## Files

PNGs are transparent unless noted. "Dark" variants are for light backgrounds.

| File | What | Use it when |
| --- | --- | --- |
| [`xhape-symbol.svg`](xhape-symbol.svg) | The projected X symbol in full colour (source geometry) | Anywhere on a dark ground; the app embeds it |
| [`app-icon.svg`](app-icon.svg) / [`app-icon.png`](app-icon.png) | Symbol on a screen-coloured rounded square | App and store icons |
| [`logo/xhape-wordmark.svg`](logo/xhape-wordmark.svg) | XHAPE lettering, ink | Text-only mark on dark grounds |
| [`logo/xhape-wordmark-dark.svg`](logo/xhape-wordmark-dark.svg) | XHAPE lettering, `#101820` | Text-only mark on light grounds |
| [`logo/xhape-lockup-horizontal.svg`](logo/xhape-lockup-horizontal.svg) | Symbol left of the wordmark | Headers, title bars, slides on dark grounds |
| [`logo/xhape-lockup-horizontal-dark.svg`](logo/xhape-lockup-horizontal-dark.svg) | Same, for light grounds | Documents, print, light web pages |
| [`logo/xhape-lockup-stacked.svg`](logo/xhape-lockup-stacked.svg) | Symbol centred above the wordmark | Square or tall spaces on dark grounds |
| [`logo/xhape-lockup-stacked-dark.svg`](logo/xhape-lockup-stacked-dark.svg) | Same, for light grounds | Square or tall spaces on light grounds |
| [`logo/xhape-lockup-horizontal-on-screen.svg`](logo/xhape-lockup-horizontal-on-screen.svg) | Horizontal lockup on the `screen` colour | Quick previews, mock-ups |
| [`logo/xhape-symbol-mono-ink.svg`](logo/xhape-symbol-mono-ink.svg) | Symbol, one colour (ink) | One-colour uses on dark grounds (engraving, stamps) |
| [`logo/xhape-symbol-mono-black.svg`](logo/xhape-symbol-mono-black.svg) | Symbol, one colour (`#101820`) | One-colour uses on light grounds (fax, print) |
| [`social-preview/xhape-social-preview.svg`](social-preview/xhape-social-preview.svg) | 1280x640 social card, self-contained (outlined text, embedded screenshot) | GitHub social preview, Open Graph; the site serves a PNG of it, `site/public/img/og-image.png` |
| [`social-preview/social-preview.html`](social-preview/social-preview.html) | The HTML the card was first laid out in | Regenerating `og-image.png` |
| [`installer/`](installer/) | Script that draws the Windows installer images | Installer art |

Previews (1024px, transparent; the dark variants are meant for light grounds):

| | | |
| --- | --- | --- |
| ![Wordmark](png/xhape-wordmark.png) | ![Wordmark, dark](png/xhape-wordmark-dark.png) | ![Horizontal lockup on screen](png/xhape-lockup-horizontal-on-screen.png) |
| ![Horizontal lockup](png/xhape-lockup-horizontal.png) | ![Horizontal lockup, dark](png/xhape-lockup-horizontal-dark.png) | ![App icon](app-icon.png) |
| ![Stacked lockup](png/xhape-lockup-stacked.png) | ![Stacked lockup, dark](png/xhape-lockup-stacked-dark.png) | ![Symbol, ink](png/xhape-symbol-mono-ink.png) |

![Social preview](../site/public/img/og-image.png)

## Colours

Tokens are in [`DESIGN.md`](../DESIGN.md); hex values are the sRGB conversion of the oklch values.

| Token | oklch | Hex | Use |
| --- | --- | --- | --- |
| `screen` | `0.175 0.024 205` | `#031315` | App ground, app icon, deep teal-black |
| `panel` | `0.255 0.014 250` | `#1E2329` | Faceplate, charcoal-blue |
| `ink` | `0.93 0.012 85` | `#EBE7DF` | Text, wordmark, symbol handles |
| `ink-dim` | `0.76 0.016 85` | `#B6B0A6` | Secondary text |
| `phosphor` | `0.87 0.17 128` | `#B4E966` | The X of the symbol, "reads" and OK |
| `phosphor-dim` | `0.6 0.12 128` | `#6B8D38` | The quad outline of the symbol |
| `amber` | `0.82 0.15 78` | `#F9B73F` | Cues and holds |
| `signal` | `0.7 0.2 32` | `#FF6247` | Vermilion: live or fault only, never decoration |
| `stage` | | `#090B0B` | Outer ground of the social preview, VJ output surround |
| Dark ink | | `#101820` | Wordmark and handles on light grounds |

## Typography

- Wordmark: Inter Bold (OFL), all caps, 0.16em letter-spacing with none after the last letter, converted to paths.
- App UI: the system font stack (see `DESIGN.md`).
- Display on the site and social card: Archivo Bold (`site/public/fonts/`).

Lockup proportions follow the launcher: a 30px symbol, 22px lettering and a 12px gap. The stacked lockup follows the
installer sidebar.

## Clear space and minimum size

- Clear space: one handle width around the symbol, about 10% of its size.
- Minimum size: symbol 16px high; lockups 24px high.

## Don'ts

- Do not recolour the X outside the variants listed above.
- No glow, drop shadow or outer stroke on the symbol or wordmark.
- Do not stretch, skew, rotate or re-space the lettering.
- No light theme for the app; the dark variants are for documents and web pages only.
- Do not use vermilion as a brand colour.

## Regenerating

- Logos and social preview SVGs: `python3 branding/scripts/build-brand.py` (needs `pip install fonttools brotli
  uharfbuzz pillow`; Inter and DejaVu Sans Mono at the Linux paths set at the top of the script).
- PNG previews in `png/`: `NODE_PATH=<node_modules with playwright> node branding/scripts/export-png.mjs`.
- Site `og-image.png`: `node branding/social-preview/render.js` (renders the HTML).
- Installer images: `python3 branding/installer/nsis-images.py`.
