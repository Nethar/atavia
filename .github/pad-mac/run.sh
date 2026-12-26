# run.sh <název> <strom> <sekund> [css]
mode=${MODE:-ancestors}; name=$1; tree=$2; secs=$3; css=$4; out=/tmp/out; mkdir -p $out; exe=${EXE:-target/debug/atavia}
rm -f /tmp/pad.js; start=$(date '+%Y-%m-%d %H:%M:%S')
ATAVIA_E2E=1 $exe > $out/$name.stdout 2>&1 & app=$!
fp() { sudo footprint -p "$1" 2>/dev/null | grep -m1 -oE 'Footprint: [0-9.]+ [KMG]B' | cut -c12-; }
sleep 6; sed -e "s#TREE#$tree#" -e "s#MODE#$mode#" .github/pad-mac/setup.js > /tmp/p; mv /tmp/p /tmp/pad.js
sleep 12
sed -e "s#NAME#$name#" -e "s#SECS#$secs#" -e "s|CSS|$css|g" .github/pad-mac/drive.js > /tmp/p; mv /tmp/p /tmp/pad.js
end=$((SECONDS + secs + 24)); i=0
while [ $SECONDS -lt $end ]; do
  l="$(date +%T)"
  for n in WebContent GPU; do for p in $(pgrep -f "com.apple.WebKit.$n"); do l="$l  $n $p $(fp $p)"; done; done
  echo "$l" >> $out/$name.pamet.txt
  i=$((i + 1)); case $i in 6|20|40) screencapture -x $out/$name-$i.jpg;; esac
  sleep 1
done
screencapture -x $out/$name-konec.jpg
wp=$(pgrep -P 1 -f com.apple.WebKit.WebContent | head -1); sudo vmmap -summary "$wp" > $out/$name.vmmap.txt 2>&1
kill $app; sleep 2
echo "==== $name  WebContent: $(grep -o "WebContent [0-9]*" $out/$name.pamet.txt | sort | uniq -c | sort -rn | head -4 | tr "\n" ";")"; cat $out/$name.js.txt 2>/dev/null | (head -3; echo ...; tail -2); awk 'NR%6==1' $out/$name.pamet.txt
log show --start "$start" --style compact --predicate 'subsystem == "com.apple.WebKit" OR sender CONTAINS "WebKit"' > $out/$name.log 2>/dev/null
grep -iE 'exceed|didTerminate|processDidTerminate|memory limit|crash|critical|pressure' $out/$name.log | cut -c1-240 | head -15
gzip -f $out/$name.log
grep -A40 "REGION TYPE" $out/$name.vmmap.txt | sort -k4 -h -r | grep -E "[0-9]M" | head -9
