# Vyřízne snímky nápovědy, složí vícedílné a uloží je jako WebP.
#   crop.py <složka se snímky> <cílová složka> [jméno …]
import json, re, sys
from collections import defaultdict
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

src, out, *only = sys.argv[1:]
Path(out).mkdir(parents=True, exist_ok=True)
CZECH = Path(__file__).resolve().parents[3] / "site/img/napoveda"
# kolik dílů vedle sebe
COLUMNS = {"nabidky": 3, "box-pisma": 3, "box-sablony": 4, "pribuzni": 1}
FONTS = ["/usr/share/fonts/truetype/inter/Inter-Medium.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]


def font(size):
    for f in FONTS:
        if Path(f).exists():
            return ImageFont.truetype(f, size)
    return ImageFont.load_default(size)


def part(png):
    image = Image.open(png).convert("RGB")
    info = json.loads(png.with_suffix(".json").read_text())
    x1, y1, x2, y2 = [round(v * 2) for v in info["rect"]]
    return image.crop((max(0, x1), max(0, y1), min(image.width, x2), min(image.height, y2))), info.get("title")


def sheet(name, parts):
    columns, gap = COLUMNS.get(name, len(parts)), 32
    head = 40 if any(t for _, t in parts) else 0
    rows = [parts[i : i + columns] for i in range(0, len(parts), columns)]
    widths = [max(r[k][0].width for r in rows if k < len(r)) for k in range(columns)]
    heights = [max(i.height for i, _ in r) + head for r in rows]
    if name == "pribuzni":
        gap = 20
    page = Image.new("RGB", (sum(widths) + gap * (columns + 1), sum(heights) + gap * (len(rows) + 1)), (243, 244, 247) if not head else "white")
    draw, y = ImageDraw.Draw(page), gap
    for r, h in zip(rows, heights):
        x = gap
        for (image, title), w in zip(r, widths):
            if title:
                draw.text((x + 6, y), title, font=font(26), fill="#5b6472")
            page.paste(image, (x, y + head))
            x += w + gap
        y += h + gap
    return page


groups = defaultdict(list)
for png in sorted(Path(src).glob("*.png"), key=lambda p: (p.stem.split(".")[0], int((re.findall(r"\.(\d+)$", p.stem) or ["0"])[0]))):
    groups[png.stem.split(".")[0]].append(png)
for name, pngs in groups.items():
    if only and name not in only:
        continue
    parts = [part(p) for p in pngs]
    image = parts[0][0] if len(parts) == 1 else sheet(name, parts)
    # stejně velký jako český obrázek, ať má na stránce stejné měřítko
    czech = CZECH / f"{name}.webp"
    width = Image.open(czech).width if czech.exists() else 1600
    if image.width > width:
        image = image.resize((width, round(image.height * width / image.width)), Image.LANCZOS)
    image.save(Path(out) / f"{name}.webp", quality=82, method=6)
    print(f"{name}: {image.width} × {image.height}")
