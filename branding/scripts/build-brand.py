"""Builds the vector brand kit: branding/logo/*.svg and branding/social-preview/xhape-social-preview.svg.

All lettering is converted to paths, so the files do not depend on installed fonts. Run from anywhere:

    python3 branding/scripts/build-brand.py

Needs: fonttools, brotli, uharfbuzz, Pillow (pip install fonttools brotli uharfbuzz pillow), the Inter and
DejaVu Sans Mono fonts at the Linux paths below, and the repo's Archivo and screenshot files.
PNG exports are made by branding/scripts/export-png.mjs.
"""
import base64, io, math
from pathlib import Path
import uharfbuzz as hb
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.teePen import TeePen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
BRAND = ROOT / "branding"
INTER_BOLD = "/usr/share/fonts/opentype/inter/Inter-Bold.otf"
INTER_MED = "/usr/share/fonts/opentype/inter/Inter-Medium.otf"
MONO = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
ARCHIVO = ROOT / "site/public/fonts/archivo-latin-wdth-normal.woff2"
SHOT = ROOT / "site/public/img/vj-workspace.webp"


def oklch(L, C, h):  # same conversion as branding/installer/nsis-images.py
    a = C * math.cos(math.radians(h)); b = C * math.sin(math.radians(h))
    l_ = L + 0.3963377774 * a + 0.2158037573 * b; m_ = L - 0.1055613458 * a - 0.0638541728 * b; s_ = L - 0.0894841775 * a - 1.2914855480 * b
    l, m, s = l_ ** 3, m_ ** 3, s_ ** 3
    r = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s
    g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s
    bb = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s
    f = lambda x: round(255 * max(0, min(1, (1.055 * x ** (1 / 2.4) - 0.055) if x > 0.0031308 else 12.92 * x)))
    return "#%02X%02X%02X" % (f(r), f(g), f(bb))


TOKENS = {  # name: (L, C, h)
    "screen": (0.175, 0.024, 205), "panel": (0.255, 0.014, 250), "panel-lo": (0.2, 0.013, 250),
    "rule-strong": (0.46, 0.018, 250), "ink": (0.93, 0.012, 85), "ink-dim": (0.76, 0.016, 85),
    "ink-faint": (0.6, 0.016, 85), "phosphor": (0.87, 0.17, 128), "phosphor-dim": (0.6, 0.12, 128),
    "amber": (0.82, 0.15, 78), "signal": (0.7, 0.2, 32),
    "grat-minor": (0.215, 0.028, 205), "grat-major": (0.3, 0.045, 205),
}
C = {k: oklch(*v) for k, v in TOKENS.items()}
STAGE = "#090B0B"
# The symbol and wordmark use fixed hex values (see branding/xhape-symbol.svg).
OUTLINE, ARMS, HANDLE, INK, DARK = "#6B8D38", "#B4E966", "#EBE7DF", "#EBE7DF", "#101820"
SCREEN_ICON = "#031315"  # the app icon ground


def n(v):
    s = ("%.2f" % v).rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


class Font:
    def __init__(self, path, variations=None):
        if str(path).endswith(".woff2"):
            t = TTFont(str(path)); t.flavor = None; buf = io.BytesIO(); t.save(buf); data = buf.getvalue()
        else:
            data = Path(path).read_bytes()
        self.face = hb.Face(data); self.font = hb.Font(self.face)
        if variations: self.font.set_variations(variations)
        self.upem = self.face.upem

    def run(self, text, size, x, baseline, tracking=0.0, trailing=True):
        """Outlines `text`. tracking is in px (added after each glyph). Returns (path d, advance, bounds)."""
        buf = hb.Buffer(); buf.add_str(text); buf.guess_segment_properties()
        hb.shape(self.font, buf, {"kern": True})
        k = size / self.upem
        sp = SVGPathPen(None, ntos=n); bp = BoundsPen(None)
        pen = x
        count = len(buf.glyph_infos)
        for i, (info, pos) in enumerate(zip(buf.glyph_infos, buf.glyph_positions)):
            t = (k, 0, 0, -k, pen + pos.x_offset * k, baseline - pos.y_offset * k)
            self.font.draw_glyph_with_pen(info.codepoint, TeePen(TransformPen(sp, t), TransformPen(bp, t)))
            pen += pos.x_advance * k + (tracking if (trailing or i < count - 1) else 0)
        return sp.getCommands(), pen - x, bp.bounds


inter_b, inter_m = Font(INTER_BOLD), Font(INTER_MED)
mono = Font(MONO)
archivo = Font(ARCHIVO, {"wght": 700, "wdth": 100})
CAP = 1490 / 2048  # Inter cap height / em


def symbol(outline=OUTLINE, arms=ARMS, handle=HANDLE):
    return (f'<path d="M20 16 L86 6 L94 92 L8 80Z" fill="none" stroke="{outline}" stroke-width="3.5" stroke-linejoin="miter"/>'
            f'<path d="M26.8 22.8 L39.1 21.5 L83 80.6 L68 78.9Z" fill="{arms}"/>'
            f'<path d="M78.8 17.2 L66.4 18.5 L19.5 73.4 L34.5 75.1Z" fill="{arms}"/>'
            + "".join(f'<rect x="{x}" y="{y}" width="10" height="10" fill="{handle}"/>' for x, y in ((15, 11), (81, 1), (89, 87), (3, 75))))


def svg(w, h, title, body, vb=(0, 0)):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{n(vb[0])} {n(vb[1])} {n(w)} {n(h)}" width="{n(w)}" height="{n(h)}" role="img">\n'
            f'  <title>{title}</title>\n  {body}\n</svg>\n')


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True); path.write_text(text, encoding="utf-8"); print(path.relative_to(ROOT), len(text))


M = 8.0  # even margin around the artwork, in symbol units (symbol box = 100)
# Launcher proportions (src/styles/launcher.css): 30px symbol, 22px lettering, 12px gap -> x100/30.
K = 100 / 30
FS, GAP = 22 * K, 12 * K
TRACK = 0.16


def wordmark_run(x, baseline, fs, fill):
    d, adv, b = inter_b.run("XHAPE", fs, x, baseline, TRACK * fs, trailing=False)
    return f'<path d="{d}" fill="{fill}"/>', adv, b


# --- wordmarks
fs = FS
_, _, b = wordmark_run(0, 0, fs, INK)
w, h = b[2] - b[0] + 2 * M, b[3] - b[1] + 2 * M
for name, col, label in (("xhape-wordmark", INK, "Xhape wordmark"), ("xhape-wordmark-dark", DARK, "Xhape wordmark, dark ink")):
    p, _, _ = wordmark_run(M - b[0], M - b[1], fs, col)
    write(BRAND / "logo" / f"{name}.svg", svg(w, h, label, p))

# --- horizontal lockup
def horizontal(sym, word, bg=None, margin=M):
    tx = 100 + GAP
    cap = FS * CAP
    p, adv, b = wordmark_run(tx, 50 + cap / 2, FS, word)
    x0, x1, y0, y1 = 3 - margin, b[2] + margin, 1 - margin, 97 + margin
    body = ""
    if bg: body += f'<rect x="{n(x0)}" y="{n(y0)}" width="{n(x1 - x0)}" height="{n(y1 - y0)}" fill="{bg}"/>'
    return x0, y0, x1 - x0, y1 - y0, body + sym + p

def stacked(sym, word):
    fs2 = 100 * 17 / 92  # the installer sidebar's proportions
    _, adv, b = wordmark_run(0, 0, fs2, word)
    cx = 51  # centre of the symbol's ink (x 3..99)
    top = 100 + 23.5  # cap top, 23.5% of the symbol below it
    p, adv, b = wordmark_run(cx - (b[0] + b[2]) / 2, top + fs2 * CAP, fs2, word)
    return 3 - M, 1 - M, 96 + 2 * M, b[3] + M - (1 - M), sym + p

LOCK = {
    "horizontal": (horizontal, "Xhape lockup, horizontal"), "stacked": (stacked, "Xhape lockup, stacked"),
}
for kind, (fn, label) in LOCK.items():
    for suffix, sym, word, t in (("", symbol(), INK, label), ("-dark", symbol(handle=DARK), DARK, label + ", for light backgrounds")):
        x, y, w, h, body = fn(sym, word)
        write(BRAND / "logo" / f"xhape-lockup-{kind}{suffix}.svg", svg(w, h, t, body, (x, y)))

x, y, w, h, body = horizontal(symbol(), INK, bg=C["screen"], margin=60)
write(BRAND / "logo" / "xhape-lockup-horizontal-on-screen.svg", svg(w, h, "Xhape lockup on the screen colour", body, (x, y)))

# --- one-colour symbols
for name, col, label in (("ink", INK, "Xhape symbol, one colour (ink)"), ("black", DARK, "Xhape symbol, one colour (dark)")):
    write(BRAND / "logo" / f"xhape-symbol-mono-{name}.svg", svg(100, 100, label, symbol(col, col, col)))

# --- social preview 1280x640
def text(font, s, size, x, base, fill, tracking=0.0):
    d, adv, _ = font.run(s, size, x, base, tracking)
    return f'<path d="{d}" fill="{fill}"/>', adv

def key(x, w, lamp, label, small, small_x, text_x):
    t1, _ = text(inter_b, label, 17, text_x, 515, C["ink"], 2.38)
    t2, _ = text(inter_m, small, 15, small_x, 514.5, C["ink-dim"])
    return (f'<rect x="{n(x + .5)}" y="486.5" width="{n(w - 1)}" height="45" fill="{C["panel-lo"]}" stroke="{C["rule-strong"]}"/>'
            f'<rect x="{n(x + 19)}" y="503" width="12" height="12" fill="{lamp}"/>{t1}{t2}')

# the screenshot: exactly the visible crop (x 687..1280, y 99..562 of the 1000px-wide image), embedded at 2x
src = Image.open(SHOT).convert("RGB")
big = src.resize((2000, round(src.height * 2000 / src.width)), Image.LANCZOS).crop((0, 0, 593 * 2, 463 * 2))
jb = io.BytesIO(); big.save(jb, "JPEG", quality=85, optimize=True)
shot_b64 = base64.b64encode(jb.getvalue()).decode()

head, _ = text(archivo, "Professional live ", 50, 72, 265, C["ink"], -0.5)
h2, _ = text(archivo, "visuals and show ", 50, 72, 318, C["ink"], -0.5)
h3, adv = text(archivo, "control ", 50, 72, 371, C["ink"], -0.5)
h4, _ = text(archivo, "for the stage.", 50, 72 + adv, 371, C["phosphor"], -0.5)
word, _ = text(inter_b, "XHAPE", 46, 186, 135, C["ink"], 7.36)
live, ladv = text(inter_b, "LIVE", 13, 696, 71, C["signal"], 2.08)
vj, _ = text(inter_b, " · VJ MODE", 13, 696 + ladv + 10, 71, C["ink-dim"], 2.08)
url, _ = text(mono, "xhape.app", 15, 72, 564, C["ink-faint"], 0.6)

social = f'''<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 1280 640" width="1280" height="640" role="img">
  <title>Xhape social preview</title>
  <defs>
    <linearGradient id="fade" gradientUnits="userSpaceOnUse" x1="486.4" y1="0" x2="921.6" y2="0"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#000"/></linearGradient>
    <linearGradient id="fade-axis" gradientUnits="userSpaceOnUse" x1="372" y1="0" x2="620" y2="0"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#000"/></linearGradient>
    <mask id="grat-mask" maskUnits="userSpaceOnUse" x="0" y="0" width="1280" height="640"><rect width="1280" height="640" fill="url(#fade)"/></mask>
    <mask id="axis-mask" maskUnits="userSpaceOnUse" x="0" y="320" width="620" height="1"><rect x="0" y="320" width="620" height="1" fill="url(#fade-axis)"/></mask>
    <pattern id="grat" width="40" height="40" patternUnits="userSpaceOnUse"><rect width="1" height="40" fill="{C["grat-minor"]}"/><rect y="39" width="40" height="1" fill="{C["grat-minor"]}"/></pattern>
    <filter id="shadow" filterUnits="userSpaceOnUse" x="-200" y="-200" width="2200" height="1200"><feGaussianBlur stdDeviation="40"/></filter>
    <clipPath id="shot-clip"><rect x="687" y="99" width="593" height="463"/></clipPath>
  </defs>
  <rect width="1280" height="640" fill="{STAGE}"/>
  <g mask="url(#grat-mask)"><rect width="1280" height="640" fill="{C["screen"]}"/><rect width="1280" height="640" fill="url(#grat)"/></g>
  <rect x="0" y="320" width="620" height="1" fill="{C["grat-major"]}" mask="url(#axis-mask)"/>
  <g transform="translate(72 72) scale(0.92)">{symbol()}</g>
  {word}
  {head}{h2}{h3}{h4}
  {key(72, 172.72, C["phosphor"], "VJ", "Live video", 152.77, 115)}
  {key(258.72, 238.44, C["amber"], "CUE", "Timecode shows", 356.22, 301.72)}
  {url}
  <rect x="676" y="61" width="10" height="10" fill="{C["signal"]}"/>{live}{vj}
  <rect x="676" y="118" width="760" height="475" fill="#000" filter="url(#shadow)"/>
  <rect x="676.5" y="88.5" width="759" height="474" fill="{C["panel"]}" stroke="{C["rule-strong"]}"/>
  <image x="687" y="99" width="593" height="463" clip-path="url(#shot-clip)" preserveAspectRatio="none" xlink:href="data:image/jpeg;base64,{shot_b64}"/>
  <rect x="669" y="81" width="14" height="14" fill="{C["ink"]}"/><rect x="669" y="556" width="14" height="14" fill="{C["ink"]}"/>
</svg>
'''
write(BRAND / "social-preview" / "xhape-social-preview.svg", social)

print("tokens:", {k: v for k, v in C.items()})
