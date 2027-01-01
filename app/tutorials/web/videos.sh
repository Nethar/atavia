#!/usr/bin/env bash
# Uloží znovu ukázky videí na úvodní stránku webu (site/video/video-*.mp4 a náhledy .webp) ze skutečného programu.
# Potřebuje totéž co ../shoot.sh (sestavený program: npm run e2e:build) a internet kvůli podkladu mapy.
#   tutorials/web/videos.sh                     česky
#   tutorials/web/videos.sh video-facts …       jen vybraná videa
#   TUTORIAL_LANG=en tutorials/web/videos.sh    v jiném jazyce, do site/video/en/ (viz ../lang.mjs)
# Víc jazyků najednou přes ../lane.sh, ale až po českých: uvnitř není internet a podklad mapy se bere z nich.
set -euo pipefail
cd "$(dirname "$0")/../.."
lang=${TUTORIAL_LANG:-cs}; site=../site/video; [ "$lang" = cs ] || site=../site/video/$lang
mkdir -p "$site"
export WEB_VIDEO_OUT=${WEB_VIDEO_OUT:-/tmp/atavia-web-video-$lang}
rm -rf "$WEB_VIDEO_OUT"
export WEB_VIDEO_ONLY="$*"
dbus-run-session -- xvfb-run -a -s "-screen 0 1440x900x24" \
  node --test --test-timeout=2400000 tutorials/web/videos.test.mjs
for mp4 in "$WEB_VIDEO_OUT"/video-*.mp4; do
  name=$(basename "$mp4" .mp4)
  ffmpeg -v error -y -i "$mp4" -vf scale=720:-2:flags=lanczos -c:v libx264 -preset slow -crf 27 -pix_fmt yuv420p -an -movflags +faststart "$site/$name.mp4"
  # náhled, než se video rozběhne: uprostřed děje
  case $name in video-tree) at=7.5 ;; video-facts) at=5.5 ;; *) at=9 ;; esac
  ffmpeg -v error -y -ss $at -i "$mp4" -frames:v 1 -vf scale=720:-2:flags=lanczos -quality 80 "$site/$name.webp"
  ls -l "$site/$name.mp4" "$site/$name.webp"
done
