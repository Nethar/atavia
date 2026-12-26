app="$1"; tree="$2"; out=/tmp/out; mkdir -p $out
sw_vers; sysctl hw.memsize; system_profiler SPDisplaysDataType | grep -i resol
start=$(date '+%Y-%m-%d %H:%M:%S')
mem() {
  for n in com.apple.WebKit.WebContent com.apple.WebKit.GPU; do
    for p in $(pgrep -f "$n"); do
      m=$(sudo footprint -p "$p" 2>/dev/null | grep -m1 -oE 'Footprint: [0-9.]+ [KMG]B')
      echo "$(date +%T) $1 | ${n##*.} $p $m"
    done
  done | tee -a $out/pamet.txt
}
shot() { screencapture -x "$out/$1.png"; }
open -n -a "$app" --env ATAVIA_E2E=1 "$tree"
sleep 25; shot 0-start; mem start
osascript -e 'tell application "System Events" to set frontmost of (first process whose bundle identifier is "cz.nethar.atavia") to true' || true
/tmp/drive list > $out/prvky.txt; head -80 $out/prvky.txt
for t in Později Zavřít Strom; do /tmp/drive press "$t"; sleep 1; done
sleep 3; shot 1-strom
/tmp/drive press "Příbuzenstvo"; sleep 3
/tmp/drive press "všechny"; sleep 12; shot 2-vsechny; mem vsechny
for i in $(seq 1 25); do
  /tmp/drive zoom 40 6; mem "$i priblizeno"; [ $i -le 2 ] && shot "kolo$i-blizko"
  /tmp/drive drag 300 200; /tmp/drive drag -500 100; /tmp/drive drag 200 -300; mem "$i posunuto"
  /tmp/drive zoom 50 -6; mem "$i oddaleno"; [ $i -le 2 ] && shot "kolo$i-daleko"
  /tmp/drive drag 200 100
done
sleep 5; shot 9-konec; mem konec
sudo log show --start "$start" --style compact --predicate 'process CONTAINS "WebKit" OR process CONTAINS "atavia" OR process CONTAINS "Atavia" OR eventMessage CONTAINS[c] "jetsam" OR eventMessage CONTAINS[c] "memorystatus"' > $out/log.txt 2>/dev/null
grep -iE 'exceed|terminat|jetsam|kill|crash|didBecomeUnresponsive|memory pressure|memoryLimit' $out/log.txt | cut -c1-260 | head -60
cp -r ~/Library/Logs/DiagnosticReports $out/ 2>/dev/null; sudo cp -r /Library/Logs/DiagnosticReports $out/sys 2>/dev/null; sudo chmod -R a+r $out
gzip $out/log.txt
