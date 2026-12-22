# Signs drawn only in Twemoji's near-black (#31373d) would vanish on a dark page: make those gray.
# Things that are meant to be black (heart, circle, squares) and pictures (ant, spider, sunglasses, telephone) stay.
BLACK = {0x25aa, 0x25fc, 0x25fe, 0x26ab, 0x2b1b, 0x1f5a4, 0x1f41c, 0x1f577, 0x1f576, 0x1f4de}
import sys, copy
from fontTools.ttLib import TTFont
f = TTFont(sys.argv[1]); pal = f["CPAL"].palettes[0]; colr = f["COLR"].table
dark = {i for i, c in enumerate(pal) if (c.red, c.green, c.blue) == (0x31, 0x37, 0x3d)}
gray = len(pal); c = copy.copy(pal[0])
f["CPAL"].palettes[0].append(type(c)(red=0x8a, green=0x93, blue=0x9c, alpha=255)); f["CPAL"].numPaletteEntries += 1
layers = colr.LayerList.Paint
def colors(p, out):
    if getattr(p, "PaletteIndex", None) is not None: out.append(p)
    if getattr(p, "ColorLine", None): out.append(None)
    if p.Format == 1:
        for l in layers[p.FirstLayerIndex:p.FirstLayerIndex + p.NumLayers]: colors(l, out)
    for a in ("Paint", "SourcePaint", "BackdropPaint"):
        if getattr(p, a, None): colors(getattr(p, a), out)
    return out
all_ = {r.BaseGlyph: colors(r.Paint, []) for r in colr.BaseGlyphList.BaseGlyphPaintRecord}
names = {v: chr(k) for k, v in f.getBestCmap().items()}
mono = {g for g, ps in all_.items() if ps and ord(names.get(g, " ")) not in BLACK and all(p is not None and p.PaletteIndex in dark for p in ps)}
shared = {id(p) for g, ps in all_.items() if g not in mono for p in ps}
for g in mono:
    for p in all_[g]:
        assert id(p) not in shared, g
        p.PaletteIndex = gray
f.save(sys.argv[2]); print(len(mono), " ".join(f"{ord(names[g]):x}" if g in names else g for g in sorted(mono)))
