#!/bin/bash
mkdir -p out in; sw_vers
swiftc -O -o gen .github/probe/gen.swift && swiftc -o probe .github/probe/probe.swift || exit 1
./gen in/IMG_0001.jpg; sips -s format heic in/IMG_0001.jpg --out in/IMG_0002.heic >/dev/null; ls -l in
open -a Photos; sleep 12; screencapture -x out/1.png
osascript -e 'tell application "System Events" to key code 36' ; sleep 3
osascript -e 'tell application "System Events" to key code 36' ; sleep 2
screencapture -x out/2.png
ax() { osascript -e "tell application \"System Events\" to tell process \"Photos\" to $1"; }
ax 'click button "Create New…" of window "Choose Library"' || ax 'click (first button of window "Choose Library" whose name starts with "Create")'
sleep 4; screencapture -x out/2b.png
osascript -e 'tell application "System Events" to key code 36'; sleep 10; screencapture -x out/2c.png
ax 'click (first button of window 1 whose name is "Get Started")'; sleep 5; screencapture -x out/2d.png
for f in in/IMG_0001.jpg in/IMG_0002.heic; do
osascript -e "with timeout of 60 seconds" -e "tell application \"Photos\" to import POSIX file \"$PWD/$f\" skip check duplicates yes" -e "end timeout"; sleep 5
done
screencapture -x out/3.png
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
