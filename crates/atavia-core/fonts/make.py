# Vyrobí statické řezy písem pro strom (viz README.md): python3 make.py <složka se zdroji> <výstup>
import sys
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools import subset

SRC, OUT = sys.argv[1], sys.argv[2]
FONTS = [
    ("AtaviaSerif", "Atavia Serif", "sourceserif4-SourceSerif4_opsz,wght.ttf", {"opsz": 14}),
    ("AtaviaGaramond", "Atavia Garamond", "ebgaramond-EBGaramond_wght.ttf", {}),
    ("AtaviaScript", "Atavia Script", "dancingscript-DancingScript_wght.ttf", {}),
    # hotové řezy: běžný a tučný soubor místo osy tloušťky
    ("AtaviaTypewriter", "Atavia Typewriter", ("CourierPrime-Regular.ttf", "CourierPrime-Bold.ttf"), {}),
    ("AtaviaNarrow", "Atavia Narrow", ("PT_Sans-Narrow-Web-Regular.ttf", "PT_Sans-Narrow-Web-Bold.ttf"), {}),
]
# písmena a interpunkce; značky (⚭ ✝ ♂ …) zůstávají na AtaviaSymbols
RANGES = [(0x20, 0x24F), (0x259, 0x259), (0x2B0, 0x37F), (0x380, 0x52F), (0x1E00, 0x1EFF), (0x2000, 0x206F), (0x20A0, 0x20BF), (0x2116, 0x2116), (0x2122, 0x2122)]
for file, family, source, axes in FONTS:
    for style, weight in (("Regular", 400), ("Bold", 700)):
        if isinstance(source, tuple):
            font = TTFont(f"{SRC}/{source[weight == 700]}")
        else:
            font = instancer.instantiateVariableFont(TTFont(f"{SRC}/{source}"), {**axes, "wght": weight})
        opt = subset.Options()
        # bez slitků: usvg při náhradě chybějícího znaku čeká stejný počet znaků v obou písmech
        opt.layout_features = ["kern", "mark", "mkmk", "ccmp", "locl"]
        opt.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
        opt.hinting = False
        s = subset.Subsetter(opt)
        s.populate(unicodes=[c for a, b in RANGES for c in range(a, b + 1)])
        s.subset(font)
        n = font["name"]
        for i, v in ((1, family), (2, style), (3, f"{file}-{style}"), (4, f"{family} {style}"), (6, f"{file}-{style}")):
            n.setName(v, i, 3, 1, 0x409)
        n.names = [r for r in n.names if r.platformID == 3 and r.langID == 0x409]
        font["OS/2"].usWeightClass = weight
        bold = style == "Bold"
        font["OS/2"].fsSelection = (font["OS/2"].fsSelection & ~0x61) | (0x20 if bold else 0x40)
        font["head"].macStyle = 1 if bold else 0
        # jinak by prohlížeč šířku písmen zaokrouhlil na celé body a text by nesouhlasil se změřeným boxem
        font["head"].flags &= ~0b11100
        font["post"].isFixedPitch = 0
        font["OS/2"].panose.bProportion = 0
        for table in ("hdmx", "LTSH", "VDMX", "gasp"):
            if table in font: del font[table]
        if "STAT" in font: del font["STAT"]
        font.save(f"{OUT}/{file}-{style}.ttf")
        cm = font.getBestCmap()
        print(file, style, len(cm), "chybí:", "".join(chr(c) for c in range(0xA1, 0x180) if c not in cm), [hex(ord(c)) for c in "*†‡·–…„“‚‘’" if ord(c) not in cm])
