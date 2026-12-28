#!/bin/bash
mkdir -p out in; sw_vers
swiftc -O -o gen .github/probe/gen.swift && swiftc -o probe .github/probe/probe.swift || exit 1
./gen in/IMG_0001.jpg; sips -s format heic in/IMG_0001.jpg --out in/IMG_0002.heic >/dev/null; ls -l in
ax() { osascript -e "tell application \"System Events\" to tell process \"Photos\" to $1"; }
key() { osascript -e "tell application \"System Events\" to key code $1"; }
shot() { screencapture -x out/$1.png; }
open -a Photos
for i in $(seq 12); do sleep 5; ax 'get name of windows' | grep -q "Choose Library" && break; key 36; done
shot 1; ax 'click (first button of window "Choose Library" whose name starts with "Create")'
sleep 4; key 36; sleep 10; shot 2
osascript -e 'with timeout of 15 seconds' -e 'tell application "Photos" to quit' -e 'end timeout'; sleep 3; pkill -x Photos; sleep 2
open -a Photos; sleep 10; key 36; sleep 3; shot 3
osascript -e "with timeout of 40 seconds" -e "tell application \"Photos\" to import {POSIX file \"$PWD/in/IMG_0001.jpg\", POSIX file \"$PWD/in/IMG_0002.heic\"} skip check duplicates true" -e "end timeout"
sleep 4; shot 4
osascript -e "with timeout of 10 seconds" -e 'tell application "Photos" to count media items' -e "end timeout" | tee out/count.txt
if ! grep -q "[1-9]" out/count.txt; then
  open -a Photos in/IMG_0001.jpg in/IMG_0002.heic; sleep 12; shot 5
  ax 'get entire contents of window 1' > out/ui-import.txt 2>&1
  ax 'click (first button of window 1 whose name starts with "Import All")' || ax 'click (first button of toolbar 1 of window 1 whose name starts with "Import All")' || key 36
  sleep 12; shot 6; ax 'keystroke "1" using command down'; sleep 3
fi
osascript -e 'tell application "Photos" to activate' -e 'tell application "System Events" to tell process "Photos"' -e 'set position of window 1 to {0, 30}' -e 'set size of window 1 to {640, 600}' -e 'end tell'
sleep 3; screencapture -x out/4.png
osascript -e 'tell application "System Events" to tell process "Photos" to get entire contents of window 1' > out/ui.txt 2>&1
./probe out 2>&1 | tee out/probe.txt || true
screencapture -x out/9.png
grep -q "=== drag" out/probe.txt || exit 1

# totéž se skutečným programem
cp .github/probe/zkouska.rs crates/atavia-core/examples/
cargo run -q -p atavia-core --example zkouska -- "$PWD/in/zkouska.atavia" || exit 1
[ -x target/debug/atavia ] || (cd app && npm ci >/dev/null 2>&1 && npm run e2e:build 2>&1 | tail -5)
ls -l target/debug/atavia || exit 1
ATAVIA_E2E=1 ./target/debug/atavia "$PWD/in/zkouska.atavia" > out/atavia.txt 2>&1 &
sleep 15
osascript -e 'tell application "System Events" to tell process "atavia"' -e 'set position of window 1 to {380, 30}' -e 'set size of window 1 to {640, 700}' -e 'end tell'
osascript -e 'tell application "Photos" to activate' -e 'tell application "System Events" to tell process "Photos" to set size of window 1 to {380, 600}'
sleep 3; screencapture -x out/a1.png
./probe out 850 500 2>&1 | tee out/drag.txt
screencapture -x out/a2.png
find "$TMPDIR/atavia-fotky" -type f -exec sips -g pixelWidth -g pixelHeight -g format {} \; -exec ls -l {} \; 2>&1 | tee out/prevzato.txt
osascript -e 'tell application "System Events" to tell process "atavia" to set frontmost to true'; sleep 1
osascript -e 'tell application "System Events" to key code 36'; sleep 5; screencapture -x out/a3.png
ls -l in
