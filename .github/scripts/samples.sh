#!/usr/bin/env bash
# Přidá do site/ukazky/ weby vytvořené z ukázkových rodokmenů (stránka site/ukazky.html).
# Weby, rodokmeny a knihy nejsou v repozitáři: jsou to soubory vydání s tagem „ukazky“,
# <klíč>-web.zip obsahuje složku <klíč>/. Když některý chybí, web se nenasadí s nefunkčním odkazem.
set -euo pipefail
cd "$(dirname "$0")/../../site"
base="https://github.com/${GITHUB_REPOSITORY:-nethar/atavia}/releases/download/ukazky"
# nejdřív vlastní doména (files-cloudflare.sh samples), jinak vydání
own="https://atavia.nethar.cz/soubory/ukazky"
mkdir -p ukazky
for key in $(cat ukazky.html ../preklady/*/ukazky.html 2>/dev/null | grep -o 'href="ukazky/[a-z0-9-]*/"' | cut -d/ -f2 | sort -u); do
  curl -fsSL --retry 2 -o "/tmp/$key.zip" "$own/$key-web.zip" ||
    curl -fsSL --retry 5 --retry-all-errors -o "/tmp/$key.zip" "$base/$key-web.zip"
  unzip -q -o "/tmp/$key.zip" -d ukazky
  test -f "ukazky/$key/index.html"
  rm "/tmp/$key.zip"
done
