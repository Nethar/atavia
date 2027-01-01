#!/bin/bash
# Vyfotí obrázky nápovědy znovu podle současné podoby programu a uloží je do site/img/<jazyk>/napoveda/.
# Potřebuje sestavený program (npm run e2e:build), tauri-driver, xvfb a Python s Pillow.
#   TUTORIAL_LANG=en tutorials/help/shoot.sh                       všechny obrázky anglicky
#   TUTORIAL_LANG=de HELP_SHOTS="card tree" tutorials/help/shoot.sh   jen vybrané soubory scénářů
#   TUTORIAL_LANG=pl HELP_ONLY="lista heslo" tutorials/help/shoot.sh  jen vybrané scény
# Víc jazyků nebo souborů najednou: každý přes ../lane.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."
lang=${TUTORIAL_LANG:-cs}; site=../site/img; [ "$lang" = cs ] || site=../site/img/$lang
export HELP_SHOTS_OUT=${HELP_SHOTS_OUT:-/tmp/atavia-napoveda} GDK_SCALE=2
rm -rf "$HELP_SHOTS_OUT"
status=0
dbus-run-session -- xvfb-run -a -s "-screen 0 2880x1800x24" \
  node --test --test-concurrency=1 --test-timeout=1800000 tutorials/help/shots.test.mjs || status=$?
# i když se některá scéna nepovede, ostatní obrázky se uloží
python3 tutorials/help/crop.py "$HELP_SHOTS_OUT" "$site/napoveda"
exit $status
