#!/bin/bash
mkdir -p out in; sw_vers
swiftc -O -o gen .github/probe/gen.swift && swiftc -o probe .github/probe/probe.swift || exit 1
./gen in/IMG_0001.jpg; sips -s format heic in/IMG_0001.jpg --out in/IMG_0002.heic >/dev/null; ls -l in
open -a Photos; sleep 12; screencapture -x out/1.png
osascript -e 'tell application "System Events" to key code 36' ; sleep 3
osascript -e 'tell application "System Events" to key code 36' ; sleep 2
screencapture -x out/2.png
for f in in/IMG_0001.jpg in/IMG_0002.heic; do
osascript -e "with timeout of 60 seconds" -e "tell application \"Photos\" to import POSIX file \"$PWD/$f\" skip check duplicates yes" -e "end timeout"; sleep 5
done
screencapture -x out/3.png
osascript -e 'tell application "Photos" to activate' -e 'tell application "System Events" to tell process "Photos"' -e 'set position of window 1 to {0, 30}' -e 'set size of window 1 to {640, 600}' -e 'end tell'
sleep 3; screencapture -x out/4.png
osascript -e 'tell application "System Events" to tell process "Photos" to get entire contents of window 1' > out/ui.txt 2>&1
timeout 120 ./probe out 2>&1 | tee out/probe.txt || true
screencapture -x out/9.png
