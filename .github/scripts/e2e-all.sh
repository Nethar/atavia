#!/usr/bin/env bash
# Celá sada testů ovládání v cloudovém vlákně (Linux): každý soubor má vlastní síť, procesy,
# složky a obrazovku, tři běží souběžně. Trvá asi 12 minut.
# Předtím musí být hotová příprava (cloud-setup.sh) a v app/ `npm run e2e:build`.
#
#   bash .github/scripts/e2e-all.sh                 celá sada
#   bash .github/scripts/e2e-all.sh about calendar  jen vyjmenované soubory
#
# Soubor, který spadne, se pustí ještě jednou sám: jen aby výpis odlišil nahodilý pád od
# trvalého. Výsledek zůstává neúspěšný, nahodilý pád se má najít a opravit.
# Výpisy jsou v /tmp/e2e-all/, souhrn se připisuje i do sdílené složky projektu.
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
[ "$(uname)" = Linux ] && [ "$(id -u)" = 0 ] || { echo "Jen pro cloudové vlákno (Linux, root)."; exit 1; }
out=/tmp/e2e-all
rm -rf $out && mkdir -p $out /tmp/mesa-cache

# zapne místní síť v odděleném prostoru, pak spustí příkaz
cat > $out/lo.py <<'P'
import fcntl, os, socket, struct, sys
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
fcntl.ioctl(s, 0x8914, struct.pack("16sh14x", b"lo", 0x1 | 0x40))
os.execvp(sys.argv[1], sys.argv[1:])
P

one() { # <číslo obrazovky> <soubor> <složka výpisů>
  local d s rc
  d=$(mktemp -d /tmp/e2eshard.XXXXXX); mkdir -p "$d"/{data,config,cache,run,tmp} "$3"; chmod 700 "$d/run"
  rm -f "/tmp/.X$1-lock" "/tmp/.X11-unix/X$1"
  s=$(date +%s)
  (cd app && MESA_SHADER_CACHE_DIR=/tmp/mesa-cache TMPDIR="$d/tmp" XDG_DATA_HOME="$d/data" XDG_CONFIG_HOME="$d/config" \
    XDG_CACHE_HOME="$d/cache" XDG_RUNTIME_DIR="$d/run" timeout -k 5 300 unshare -n -p -f --mount-proc --kill-child \
    python3 /tmp/e2e-all/lo.py dbus-run-session -- xvfb-run -n "$1" -s "-screen 0 1440x900x24" \
    node --test --test-concurrency=1 --test-timeout=120000 "e2e/$2.test.mjs") > "$3/$2.log" 2>&1
  rc=$?
  rm -rf "$d"
  echo "$2 $rc $(($(date +%s) - s))s" >> "$3/souhrn"
}
export -f one
run() { # <složka výpisů> <souběh>; soubory ze standardního vstupu
  nl -v 200 -w1 -s' ' | xargs -P "$2" -L1 bash -c 'one "$1" "$2" "$0"' "$1"
}

if [ $# -gt 0 ]; then files=$(printf '%s\n' "$@"); else files=$(cd app/e2e && ls ./*.test.mjs | sed 's/^\.\///; s/\.test\.mjs$//'); fi
start=$(date +%s)
echo "$files" | run $out/prvni 3
bad=$(awk '$2 != 0 { print $1 }' $out/prvni/souhrn)
total=$(echo "$files" | wc -l); done_=$(wc -l < $out/prvni/souhrn)
if [ -n "$bad" ]; then echo "$bad" | run $out/znovu 1; fi
summary="$(git rev-parse --abbrev-ref HEAD) $(git rev-parse --short HEAD) $(date -u +%FT%TZ): $done_/$total souborů, $(($(date +%s) - start)) s, spadlo: ${bad:-nic}"
summary=$(echo "$summary" | tr '\n' ' ')
[ -n "$bad" ] && summary="$summary; samostatně znovu: $(tr '\n' ';' < $out/znovu/souhrn)"
echo "$summary"
shared=/mnt/project-files/prostredi
[ -d "$shared/" ] && [ $# = 0 ] && mkdir -p $shared/e2e-vysledky && echo "$summary" > "$shared/e2e-vysledky/$(git rev-parse --short HEAD)-$(date -u +%Y%m%d-%H%M%S).txt"
for f in $bad; do echo "--- $f"; grep -E '^ *not ok|error:|nenalezeno|nezmizelo' "$out/prvni/$f.log" | head -20; done
[ -z "$bad" ] && [ "$done_" = "$total" ]
