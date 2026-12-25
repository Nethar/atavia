"""Složí ukázky do nápovědy ze snímků, které uložila camera.mjs.

Použití: python3 film.py <složka se snímky> <cílová složka> [název ukázky…]
Vznikne <název>.mp4 a úvodní obrázek <název>.webp. Potřebuje Pillow a ffmpeg.
"""

import json
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

W, H, BAR, FPS = 1280, 800, 72, 25
INK, PAPER = (15, 33, 38), (238, 242, 241)
RED = (217, 72, 41)
ARROW = [(0, 0), (0, 17), (4, 13.4), (6.7, 19.6), (9.3, 18.5), (6.6, 12.4), (12, 12.2)]
FONTS = ["/usr/share/fonts/opentype/inter/Inter-Medium.otf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]


def font(size):
    return ImageFont.truetype(next(f for f in FONTS if Path(f).exists()), size)


def bar(text):
    """Pruh s titulkem. Je nahoře, dole by ho zakrylo ovládání videa."""
    image = Image.new("RGB", (W, BAR), INK)
    size = 30
    while font(size).getlength(text) > W - 60:
        size -= 1
    ImageDraw.Draw(image).text((W / 2, BAR / 2), text, font=font(size), fill=PAPER, anchor="mm")
    return image


def cursor_layer(click):
    """Ukazatel myši (a kroužek kolem něj při kliknutí), kreslený ve čtyřnásobné velikosti kvůli hladkým hranám."""
    s, half = 4, 60
    layer = Image.new("RGBA", (2 * half * s, 2 * half * s))
    draw = ImageDraw.Draw(layer)
    c = half * s
    if click is not None:
        r = (12 + 30 * click) * s
        draw.ellipse((c - r, c - r, c + r, c + r), outline=(*RED, round(255 * (1 - click))), width=5 * s)
    draw.polygon([(c + x * 1.7 * s, c + y * 1.7 * s) for x, y in ARROW], fill="black", outline="white", width=2 * s)
    return layer.resize((2 * half, 2 * half), Image.LANCZOS), half


def ease(t):
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return {k: a[k] + (b[k] - a[k]) * t for k in a}


class Film:
    def __init__(self, folder):
        self.folder = folder
        data = json.loads((folder / "steps.json").read_text())
        self.steps, self.size = data["steps"], data["size"]
        self.name, self.image, self.bars = None, None, {}
        self.key, self.screen = None, None

    def frame(self, step, cursor, view, click=None, pointer=True):
        if step["shot"] != self.name:
            self.name = step["shot"]
            self.image = Image.open(self.folder / self.name).convert("RGB")
        key = (self.name, *(round(v, 2) for v in view.values()))
        if key != self.key:
            s = self.image.width / self.size["w"]
            box = (view["x"] * s, view["y"] * s, (view["x"] + view["w"]) * s, (view["y"] + view["h"]) * s)
            box = (max(0, box[0]), max(0, box[1]), min(self.image.width, box[2]), min(self.image.height, box[3]))
            self.key, self.screen = key, self.image.resize((W, H), Image.LANCZOS, box=box)
        text = step["caption"]
        if text not in self.bars:
            self.bars[text] = bar(text)
        out = Image.new("RGB", (W, H + BAR))
        out.paste(self.screen, (0, BAR))
        if pointer:
            layer, half = cursor_layer(click)
            x = (cursor["x"] - view["x"]) * W / view["w"]
            y = (cursor["y"] - view["y"]) * H / view["h"] + BAR
            out.paste(layer, (round(x) - half, round(y) - half), layer)
        out.paste(self.bars[text], (0, 0))
        return out

    def render(self, target):
        name = self.folder.name
        ffmpeg = subprocess.Popen(
            ["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H + BAR}", "-r", str(FPS), "-i", "-",
             "-c:v", "libx264", "-preset", "slow", "-crf", "28", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(target / f"{name}.mp4")],
            stdin=subprocess.PIPE,
        )
        cursor, view = self.steps[0]["cursor"], self.steps[0]["view"]
        elapsed, frames, last, last_key = 0, 0, None, None
        for step in self.steps:
            if step.get("poster"):
                self.frame(step, step["cursor"], step["view"], pointer=False).save(target / f"{name}.webp", quality=84, method=6)
                continue
            start, elapsed = elapsed, elapsed + step["ms"]
            while frames * 1000 / FPS < elapsed:
                t = (frames * 1000 / FPS - start) / step["ms"]
                click = t if step.get("click") else None
                state = (step["shot"], step["caption"], click, *mix(cursor, step["cursor"], ease(t)).values(), *mix(view, step["view"], ease(t)).values())
                if state != last_key:
                    last_key = state
                    last = self.frame(step, mix(cursor, step["cursor"], ease(t)), mix(view, step["view"], ease(t)), click).tobytes()
                ffmpeg.stdin.write(last)
                frames += 1
            cursor, view = step["cursor"], step["view"]
        ffmpeg.stdin.close()
        if ffmpeg.wait():
            sys.exit(f"{name}: ffmpeg selhal")
        print(f"{name}: {frames / FPS:.0f} s, {(target / f'{name}.mp4').stat().st_size // 1024} kB")


def compose(folder, target):
    Film(folder).render(target)


if __name__ == "__main__":
    source, target, only = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
    folders = [f.parent for f in sorted(source.glob("*/steps.json")) if not only or f.parent.name in only]
    with ProcessPoolExecutor(max_workers=3) as pool:
        list(pool.map(compose, folders, [target] * len(folders)))
