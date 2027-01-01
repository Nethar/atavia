#!/bin/bash
# Spustí příkaz ve vlastním síťovém a procesovém prostoru, s vlastní domovskou složkou a obrazovkou, takže jde
# natáčet víc jazyků nebo návodů najednou (program i tauri-driver smějí jinak běžet jen jednou). Jen Linux, jako root.
#   tutorials/lane.sh <jméno> <příkaz…>
set -euo pipefail
home=$(mktemp -d "/tmp/atavia-lane-$1-XXXX"); shift
trap 'rm -rf "$home"' EXIT
mkdir -p "$home/.cargo/bin" && ln -s "$HOME/.cargo/bin/tauri-driver" "$home/.cargo/bin/"
# podklad mapy stažený dřív (uvnitř není internet)
tiles=.cache/cz.nethar.atavia/tiles
[ -d "$HOME/$tiles" ] && mkdir -p "$home/${tiles%/*}" && cp -r "$HOME/$tiles" "$home/$tiles"
export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
HOME=$home XDG_RUNTIME_DIR=$home TMPDIR=$home unshare -n -p -f --mount-proc bash -c \
  'python3 -c "import fcntl, socket, struct; fcntl.ioctl(socket.socket(), 0x8914, struct.pack(\"16sh14x\", b\"lo\", 0x49))"; exec "$@"' _ "$@"
