#!/usr/bin/env python3
"""Build the bundled CJK subset font for #853 Part 2.

Noto Sans CJK SC (SIL OFL 1.1) is a CFF/OTF collection; egui's font loader
(ab_glyph) needs TrueType `glyf` outlines. This script:

1. Extracts the SC face (index 2) from NotoSansCJK-Regular.ttc.
2. Subsets to GB2312 + punctuation + every non-ASCII character in
   `assets/i18n/zh-CN.toml`, so the shipped catalogue always renders.
3. Converts the CFF cubic outlines to TrueType quadratic outlines
   (fontTools cu2qu, max error 1 font unit).
4. Writes `assets/ui/fonts/NotoSansSC-Regular-Subset.ttf`.

Requires `fonttools` (`pip install fonttools`). The source TTC is a system
font, not committed; the resulting TTF and OFL.txt are committed, with a
row in `assets/ui/LICENSES.md`.
"""

from __future__ import annotations

import os
from pathlib import Path

from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables import _g_l_y_f as glyf_mod
from fontTools.ttLib.tables import _l_o_c_a as loca_mod

ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc")
OUT = ROOT / "assets/ui/fonts/NotoSansSC-Regular-Subset.ttf"
CATALOG = ROOT / "assets/i18n/zh-CN.toml"
MAX_CUBIC_ERR = 1.0


def wanted_codepoints() -> set[int]:
    text = CATALOG.read_text(encoding="utf-8")
    chars = {ord(ch) for ch in text if ord(ch) > 127}
    chars.update(range(0x20, 0x7F))
    # GB2312 levels 1 and 2 plus full-width punctuation: room for new
    # translations without rebuilding the font on every string addition.
    for b1 in range(0xB0, 0xF8):
        for b2 in range(0xA1, 0xFF):
            try:
                chars.add(ord(bytes([b1, b2]).decode("gb2312")))
            except UnicodeDecodeError:
                pass
    return chars


def build() -> None:
    from fontTools.ttLib import TTCollection

    coll = TTCollection(str(SOURCE))
    font = coll.fonts[2]  # Noto Sans CJK SC
    names = [n.toUnicode() for n in font["name"].names if n.nameID == 1]
    if not any("SC" in n for n in names):
        raise SystemExit(f"unexpected face at index 2: {names[:2]}")

    opts = Options()
    opts.layout_features = ["*"]
    opts.name_IDs = ["*"]
    opts.name_legacy = True
    opts.name_languages = ["*"]
    opts.desubroutinize = True
    sub = Subsetter(options=opts)
    sub.populate(unicodes=wanted_codepoints())
    sub.subset(font)

    # Convert CFF cubic outlines to TrueType quadratic outlines.
    glyph_order = font.getGlyphOrder()
    gs = font.getGlyphSet()
    new_glyf = glyf_mod.table__g_l_y_f()
    new_glyf.glyphs = {}
    new_glyf.glyphOrder = glyph_order
    for name in glyph_order:
        pen = TTGlyphPen(gs)
        gs[name].draw(Cu2QuPen(pen, MAX_CUBIC_ERR, reverse_direction=True))
        new_glyf[name] = pen.glyph()
    font["glyf"] = new_glyf
    font["head"].glyphDataFormat = 0
    for tag in ("CFF ", "VORG", "vhea", "vmtx"):
        if tag in font:
            del font[tag]
    font.sfntVersion = "\x00\x01\x00\x00"
    font["loca"] = loca_mod.table__l_o_c_a()
    font.recalcBBoxes = True
    for name in glyph_order:
        new_glyf[name].recalcBounds(new_glyf)
    font["maxp"].recalc(font)

    OUT.parent.mkdir(parents=True, exist_ok=True)
    font.save(str(OUT))
    print(f"wrote {OUT} ({OUT.stat().st_size} bytes, {len(glyph_order)} glyphs)")


if __name__ == "__main__":
    build()
