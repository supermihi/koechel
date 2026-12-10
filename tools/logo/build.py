"""Build the Köchel logo SVGs (wordmark and app icons) as outlines.

Usage: python3 tools/logo/build.py <Fraunces variable font .ttf> <out dir>

The font is Fraunces (SIL OFL 1.1), variable axes opsz/wght/SOFT/WONK.
See assets/logo/README.md for where to get it and what the files are.

Construction (matches the design canvas the logo was drawn on):
- Fraunces, wght 600, SOFT 0, WONK 1, opsz = rendered size in px.
- "K", then the "o" turned 45° clockwise, then "chel" (kerned).
  Letter spacing -1/104 em after every letter except the "o".
- The umlaut is two brass dots centred over the "o".
"""

import math
import sys
from pathlib import Path

import uharfbuzz as hb
from fontTools.misc.transform import Transform
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

GREEN = "#1F4D3A"
BRASS = "#B8893B"
IVORY = "#F6F2E8"
BRASS_ON_DARK = "#E2B862"
ICON_BRASS = "#D4A54E"

ANGLE = 45  # degrees, clockwise
# The "o" is an inline box one em tall: its turning point sits this far
# above the baseline (61% down a 1em line box of this font's metrics).
O_PIVOT_EM = 0.2515


class Font:
    def __init__(self, path):
        self.data = Path(path).read_bytes()
        self.tt = TTFont(path)
        self.upem = self.tt["head"].unitsPerEm
        self.hb_face = hb.Face(self.data)

    def at(self, opsz):
        loc = {"opsz": opsz, "wght": 600, "SOFT": 0, "WONK": 1}
        hb_font = hb.Font(self.hb_face)
        hb_font.set_variations(loc)
        glyphs = self.tt.getGlyphSet(location=loc)
        order = self.tt.getGlyphOrder()

        def shape(text):
            buf = hb.Buffer()
            buf.add_str(text)
            buf.guess_segment_properties()
            hb.shape(hb_font, buf, {"kern": True, "liga": True})
            return [
                (order[i.codepoint], p.x_advance, p.x_offset, p.y_offset)
                for i, p in zip(buf.glyph_infos, buf.glyph_positions)
            ]

        return shape, glyphs


class Drawing:
    """Collects outlines (in output coordinates, y down) and their bounds."""

    def __init__(self):
        self.paths = []  # (fill, d)
        self.bounds = None

    def glyph(self, glyphs, name, transform, fill):
        pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.2f}".rstrip("0").rstrip("."))
        glyphs[name].draw(TransformPen(pen, transform))
        self.paths.append((fill, pen.getCommands()))
        bp = BoundsPen(glyphs)
        glyphs[name].draw(TransformPen(bp, transform))
        self._grow(bp.bounds)

    def dot(self, cx, cy, r, fill):
        self.paths.append((fill, None, (cx, cy, r)))
        self._grow((cx - r, cy - r, cx + r, cy + r))

    def _grow(self, b):
        if b is None:
            return
        if self.bounds is None:
            self.bounds = b
        else:
            x0, y0, x1, y1 = self.bounds
            self.bounds = (min(x0, b[0]), min(y0, b[1]), max(x1, b[2]), max(y1, b[3]))

    def body(self):
        out = []
        for item in self.paths:
            if item[1] is None:
                fill, _, (cx, cy, r) = item
                out.append(f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{r:.2f}" fill="{fill}"/>')
            else:
                fill, d = item
                out.append(f'<path fill="{fill}" d="{d}"/>')
        return "\n  ".join(out)


def o_with_dots(drawing, shape, glyphs, upem, x, baseline, scale, ink, dot_ink, dot_dx_em, dot_y_em, dot_r_em):
    """Draw the turned "o" with its x at x (output units); return its advance."""
    (name, adv, _, _), = shape("o")
    cx = x + adv / 2 * scale
    pivot_y = baseline - O_PIVOT_EM * upem * scale
    t = (
        Transform()
        .translate(cx, pivot_y)
        .rotate(math.radians(ANGLE))
        .translate(-cx, -pivot_y)
        .translate(x, baseline)
        .scale(scale, -scale)
    )
    drawing.glyph(glyphs, name, t, ink)
    em = upem * scale
    for side in (-1, 1):
        drawing.dot(cx + side * dot_dx_em * em, baseline - dot_y_em * em, dot_r_em * em, dot_ink)
    return adv * scale


def wordmark(font, ink, dot_ink):
    size = 104  # px: opsz, and the size the spacing was tuned at
    shape, glyphs = font.at(size)
    upem = font.upem
    spacing = -upem / size  # -1px at 104px, in font units
    d = Drawing()
    x = 0.0
    for name, adv, xo, yo in shape("K"):
        d.glyph(glyphs, name, Transform().translate(x + xo, -yo).scale(1, -1), ink)
        x += adv + spacing
    x += o_with_dots(d, shape, glyphs, upem, x, 0.0, 1.0, ink, dot_ink, 0.1125, 0.625, 0.0625)
    for name, adv, xo, yo in shape("chel"):
        d.glyph(glyphs, name, Transform().translate(x + xo, -yo).scale(1, -1), ink)
        x += adv + spacing
    x0, y0, x1, y1 = d.bounds
    pad = upem * 0.04
    vb = (x0 - pad, y0 - pad, x1 - x0 + 2 * pad, y1 - y0 + 2 * pad)
    px = size / upem
    return svg(vb, vb[2] * px, vb[3] * px, d.body(), "Köchel")


def icon(font, size, radius, font_px, pad_bottom, dot_dx_em, dot_y_em, dot_r_em):
    """The ö in a rounded square, laid out as the canvas did (flex-centred line box)."""
    shape, glyphs = font.at(font_px)
    upem = font.upem
    scale = font_px / upem
    ascent, descent = 0.978, 0.255  # hhea metrics of Fraunces, in em
    half_leading = (1 - (ascent + descent)) / 2
    box_top = ((size - pad_bottom) - font_px) / 2
    baseline = box_top + (ascent + half_leading) * font_px
    (_, adv, _, _), = shape("o")
    x = size / 2 - adv * scale / 2
    d = Drawing()
    o_with_dots(d, shape, glyphs, upem, x, baseline, scale, IVORY, ICON_BRASS, dot_dx_em, dot_y_em, dot_r_em)
    body = f'<rect width="{size}" height="{size}" rx="{radius}" fill="{GREEN}"/>\n  ' + d.body()
    return svg((0, 0, size, size), size, size, body, "Köchel")


def svg(vb, w, h, body, label):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb[0]:.2f} {vb[1]:.2f} {vb[2]:.2f} {vb[3]:.2f}" '
        f'width="{w:.1f}" height="{h:.1f}" role="img" aria-label="{label}">\n  {body}\n</svg>\n'
    )


def main():
    font_path, out = sys.argv[1], Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    font = Font(font_path)
    files = {
        "koechel-wordmark.svg": wordmark(font, GREEN, BRASS),
        "koechel-wordmark-dark.svg": wordmark(font, IVORY, BRASS_ON_DARK),
        # Icons: one per size range, as tuned on the canvas.
        "koechel-icon.svg": icon(font, 96, 22, 92, 6, 0.1125, 0.625, 0.0625),
        "koechel-icon-48.svg": icon(font, 48, 11, 46, 3, 0.1125, 0.64375, 0.08125),
        "koechel-icon-24.svg": icon(font, 24, 6, 24, 2, 0.125, 0.65625, 0.09375),
    }
    for name, text in files.items():
        (out / name).write_text(text)
        print(out / name)


if __name__ == "__main__":
    main()
