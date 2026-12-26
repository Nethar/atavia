# které měřítko displeje opravdu něco nakreslí; výsledek do /tmp/scale
mkdir -p /tmp/out
colors() { /tmp/v/bin/python -c "
import sys
from PIL import Image
im=Image.open(sys.argv[1]).convert('RGB'); w,h=im.size
print(len(set(im.crop((w//4,h//10,w*95//100,h*85//100)).resize((400,300),0).getdata())))" "$1" 2>/dev/null; }
for s in 2 0 1; do
  rm -f /tmp/pad.js; ATAVIA_E2E=1 PAD_SCALE=$s target/debug/atavia >/dev/null 2>&1 & a=$!
  sleep 6; sed -e "s#TREE#/tmp/none/strom.atavia#" -e "s#MODE#ancestors#" .github/pad-mac/setup.js > /tmp/p; mv /tmp/p /tmp/pad.js
  sleep 12; screencapture -x /tmp/out/zkouska-$s.png; kill $a; sleep 2
  c=$(colors /tmp/out/zkouska-$s.png); echo "meritko $s barev $c"
  if [ "${c:-0}" -gt 150 ]; then echo $s > /tmp/scale; exit 0; fi
done
echo "okno je prázdné"; exit 1
