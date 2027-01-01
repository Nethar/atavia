#!/bin/bash
# Natočí ukázky do nápovědy znovu podle současné podoby programu a uloží je do site/img/napoveda/.
# Potřebuje sestavený program (npm run e2e:build), tauri-driver, xvfb, ffmpeg a Python s Pillow.
#   tutorials/shoot.sh                     všechny ukázky
#   tutorials/shoot.sh navod-kniha …       složí jen vybrané (natočí se vždy celý návod)
#   TUTORIAL=first tutorials/shoot.sh      jen jeden návod (first.test.mjs)
#   TUTORIAL_LANG=en tutorials/shoot.sh    v jiném jazyce, do site/img/en/napoveda/ (viz lang.mjs)
set -euo pipefail
cd "$(dirname "$0")/.."
lang=${TUTORIAL_LANG:-cs}; site=../site/img; [ "$lang" = cs ] || site=../site/img/$lang
export TUTORIAL_OUT=${TUTORIAL_OUT:-/tmp/atavia-navody} GDK_SCALE=2
rm -rf "$TUTORIAL_OUT"
mkdir -p "$site/napoveda"
dbus-run-session -- xvfb-run -a -s "-screen 0 2880x1800x24" \
  node --test --test-concurrency=1 --test-timeout=600000 tutorials/${TUTORIAL:-*}.test.mjs
python3 tutorials/film.py "$TUTORIAL_OUT" "$site/napoveda" "$@"
