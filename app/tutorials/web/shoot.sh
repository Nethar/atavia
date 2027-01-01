#!/usr/bin/env bash
# Vyfotí znovu obrázky na web (site/img/*.webp) podle současné podoby programu.
# Potřebuje totéž co ../shoot.sh (sestavený program: npm run e2e:build).
#   tutorials/web/shoot.sh             všechny obrázky
#   tutorials/web/shoot.sh vejir …     uloží jen vybrané (vyfotí se vždy všechny)
#   TUTORIAL_LANG=en tutorials/web/shoot.sh   v jiném jazyce, do site/img/en/ (viz ../lang.mjs)
set -euo pipefail
cd "$(dirname "$0")/../.."
lang=${TUTORIAL_LANG:-cs}; site=../site/img; [ "$lang" = cs ] || site=../site/img/$lang
mkdir -p "$site"
export WEB_SHOTS_OUT=${WEB_SHOTS_OUT:-/tmp/atavia-web} GDK_SCALE=2
rm -rf "$WEB_SHOTS_OUT"
dbus-run-session -- xvfb-run -a -s "-screen 0 2880x1800x24" \
  node --test --test-timeout=600000 tutorials/web/shots.test.mjs
python3 - "$WEB_SHOTS_OUT" "$site" "$@" <<'PY'
import json, sys
from pathlib import Path
from PIL import Image

src, out, *only = sys.argv[1:]
for png in sorted(Path(src).glob("*.png")):
    if only and png.stem not in only:
        continue
    image = Image.open(png).convert("RGB")
    rect = json.loads(png.with_suffix(".json").read_text())
    if rect:
        image = image.crop([round(v * 2) for v in rect])
    image.thumbnail((2000, 2000), Image.LANCZOS)
    target = Path(out) / f"{png.stem}.webp"
    image.save(target, quality=84, method=6)
    print(target, image.size, target.stat().st_size // 1024, "kB")
PY
# obrázek pro sdílení odkazu na web se skládá z vějíře
python3 tutorials/web/card.py ../site "$lang"
