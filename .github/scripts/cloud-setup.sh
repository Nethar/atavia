#!/bin/bash
# Příprava cloudového vlákna: systémové knihovny, tauri-driver, balíčky npm a zkompilované
# závislosti ze sdílené složky projektu. Pouští se na pozadí hned na začátku práce:
#   nohup bash .github/scripts/cloud-setup.sh >/tmp/cloud-setup.log 2>&1 &
# Hotovo je, až vznikne /tmp/cloud-setup.done. Mimo cloud nedělá nic.
#
# Vlastní kód programu se vždycky kompiluje znovu, uložené jsou jen závislosti. Když pro
# aktuální Cargo.lock a překladač uložené nejsou, skript je zkompiluje a uloží pro další vlákna.
set -uo pipefail
CACHE=${ATAVIA_CACHE:-/mnt/project-files/prostredi/sestaveni}
[ "$(uname)" = Linux ] && [ "$(id -u)" = 0 ] && [ -d "${CACHE%/*/*}/" ] || { echo "Mimo cloud, nic se nedělá."; exit 0; }
cd "$(dirname "$0")/../.." || exit 1
rm -f /tmp/cloud-setup.done
export DEBIAN_FRONTEND=noninteractive

# OpenSSL ze systému (jinak se kompiluje několik minut) a bez ladicích informací; CI a vydání
# tohle nastavení nemají a sestavují s přibaleným OpenSSL.
mkdir -p "$HOME/.cargo/bin"
cat > "$HOME/.cargo/config.toml" <<EOF
[env]
OPENSSL_NO_VENDOR = "1"
[profile.dev]
debug = 0
EOF

apt_install() {
  apt-get update -qq
  apt-get install -y -qq zstd libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev libssl-dev \
    libayatana-appindicator3-dev webkit2gtk-driver xvfb dbus-x11 webp
}
apt_install >/tmp/cloud-setup-apt.log 2>&1 & apt=$!
npm --prefix app ci >/tmp/cloud-setup-npm.log 2>&1 & npm=$!
wait $apt || echo "Instalace knihoven selhala, viz /tmp/cloud-setup-apt.log"
wait $npm || echo "npm ci selhalo, viz /tmp/cloud-setup-npm.log"

# Číslo verze programu v Cargo.lock závislosti nemění, proto se do klíče nepočítá.
key=$( (rustc -vV; cat "$HOME/.cargo/config.toml"; tr '\n' ' ' < Cargo.lock | sed -E 's/name = "atavia(-core)?" version = "[^"]*"//g') | sha256sum | cut -c1-16)
saved=$CACHE/$key
ready=; [ -f "$saved/hotovo" ] && ready=1

if [ ! -d target/debug ] && [ "$ready" ]; then
  mkdir -p target
  # nejdřív kontrola součtů, poškozený balík se nerozbalí
  if (cd "$saved" && sha256sum --quiet -c hotovo) && cat "$saved"/dil.* | tar --zstd -xf - -C target; then
    echo "Závislosti obnovené z $saved"
  else
    echo "Uložené závislosti nejdou použít, zkompilují se znovu"
    rm -rf target
    ready=
  fi
fi

if [ -x target/tools/tauri-driver ]; then
  cp target/tools/tauri-driver "$HOME/.cargo/bin/"
elif [ ! -x "$HOME/.cargo/bin/tauri-driver" ]; then
  CARGO_TARGET_DIR=/tmp/tauri-driver cargo install tauri-driver --locked >/tmp/cloud-setup-driver.log 2>&1 \
    || echo "tauri-driver se nenainstaloval, viz /tmp/cloud-setup-driver.log"
  rm -rf /tmp/tauri-driver
fi
touch /tmp/cloud-setup.done
echo "Připraveno"
[ "$ready" ] && exit 0

# Uložení pro další vlákna; běží dál na pozadí a práci nebrání.
{ npm --prefix app run e2e:build && cargo test --workspace --no-run \
  && cargo clippy --workspace --all-targets; } >/tmp/cloud-setup-build.log 2>&1 \
  || { echo "Sestavení selhalo, nic se neukládá, viz /tmp/cloud-setup-build.log"; exit 0; }
mkdir -p target/tools && cp "$HOME/.cargo/bin/tauri-driver" target/tools/ || exit 0
part=/tmp/cloud-setup-parts
rm -rf $part && mkdir -p $part "$saved"
(
  cd target || exit 1
  {
    echo tools
    find debug/deps -maxdepth 1 -type f ! -name '*atavia*' \( -name '*.rlib' -o -name '*.rmeta' -o -name '*.so' -o -name '*.d' \)
    find debug/build debug/.fingerprint -mindepth 1 -maxdepth 1 ! -name 'atavia*'
  } | tar -cf - -T - | zstd -T0 -6 -q
) | split -b 64M - $part/dil. || exit 0
# hotovo (součty dílů) se zapisuje naposled, takže rozdělaný balík nikdo nepoužije
cp $part/dil.* "$saved/" && (cd $part && sha256sum dil.*) > /tmp/cloud-setup-sums && cp /tmp/cloud-setup-sums "$saved/hotovo" \
  && echo "Závislosti uložené do $saved"
rm -rf $part
