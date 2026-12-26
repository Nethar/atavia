import sys, os, random
from PIL import Image, ImageDraw
kind, out = sys.argv[1], sys.argv[2]
os.makedirs(out, exist_ok=True)
G = 8
N = 2 ** G - 1
size = {"small": (600, 800), "large": (3000, 4000)}.get(kind)
JM = ['František Řehoř', 'Žofie Ľudmila', 'Иван', 'Ἰωάννης', 'Jan ⚔', 'Marie 🌹', 'O’Neill', 'יוסף', '王', 'Kateřina (Káča)', 'Josef ½', 'Anna']
L = ["0 HEAD", "1 SOUR X", "1 GEDC", "2 VERS 5.5.1", "2 FORM LINEAGE-LINKED", "1 CHAR UTF-8"]
for i in range(1, N + 1):
    male = i % 2 == 0 or i == 1
    L += [f"0 @I{i}@ INDI", f"1 NAME {JM[i % len(JM)]} /Vzor{i}/", f"1 SEX {'M' if male else 'F'}",
          "1 BIRT", f"2 DATE {1990 - 28 * (i.bit_length() - 1)}", "2 PLAC Praha"] + (["1 DEAT", f"2 DATE {2050 - 28 * (i.bit_length() - 1)}", "2 PLAC Kutná Hora"] if i > 3 else [])
    if size:
        random.seed(i)
        im = Image.effect_noise((size[0] // 8, size[1] // 8), 30).resize(size).convert("RGB")
        d = ImageDraw.Draw(im)
        c = tuple(random.randrange(256) for _ in range(3))
        d.ellipse([size[0] * .25, size[1] * .15, size[0] * .75, size[1] * .6], fill=c)
        im.save(f"{out}/p{i}.jpg", quality=85)
        L += ["1 OBJE", "2 FORM jpg", f"2 FILE {out}/p{i}.jpg", "2 TITL Portrét", "2 _PRIM Y"]
    if 2 * i <= N: L.append(f"1 FAMC @F{i}@")
    if i > 1: L.append(f"1 FAMS @F{i // 2}@")
for i in range(1, N // 2 + 1):
    L += [f"0 @F{i}@ FAM", f"1 HUSB @I{2*i}@", f"1 WIFE @I{2*i+1}@", f"1 CHIL @I{i}@", "1 MARR", f"2 DATE {1988 - 28 * (i.bit_length() - 1)}"]
L.append("0 TRLR")
open(f"{out}/strom.ged", "w").write("\n".join(L) + "\n")
