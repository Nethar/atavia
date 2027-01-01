#!/usr/bin/env bash
# Kontroly před otevřením a spojením PR. Běží v cloudovém vlákně nebo na vlastním počítači,
# GitHub je u PR nepouští. Vybere si je podle toho, co se proti main změnilo.
#
#   bash .github/scripts/pr-check.sh [soubor s popisem PR] [--oprava-seznamu-zmen]
#
# Popis PR je potřeba, když se mění rozhraní a nápověda ne („Nápověda: beze změny, <důvod>“).
# --oprava-seznamu-zmen dovolí opravit oddíly vydaných verzí v site/zmeny.html.
# Testy ovládání se pouštějí zvlášť: .github/scripts/e2e-all.sh (skript na konci napíše, jestli jsou potřeba).
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
body=; fix=
for a in "$@"; do if [ "$a" = --oprava-seznamu-zmen ]; then fix=1; else body=$(cat "$a") || exit 1; fi; done
[ -z "$(git status --porcelain)" ] || { echo "Nejdřív všechno zapsat do commitu."; exit 1; }
git fetch -q origin main || exit 1
if ! git merge-base --is-ancestor origin/main HEAD; then
  echo "Větev neobsahuje poslední main. Nejdřív git merge origin/main, ať se zkouší to, co po spojení vznikne."; exit 1
fi
tmp=$(mktemp -d); trap 'git worktree remove -f "$tmp/pred" 2>/dev/null; rm -rf "$tmp"' EXIT
git -c core.quotePath=false diff --name-only origin/main HEAD > "$tmp/zmeny.txt"
changed() { grep -qE "$1" "$tmp/zmeny.txt"; }
failed=()
step() { # <název> <příkaz…>
  local name=$1; shift
  if "$@" > "$tmp/log" 2>&1; then echo "✓ $name"; else echo "✗ $name"; tail -60 "$tmp/log"; failed+=("$name"); fi
}

guard() { git show origin/main:site/zmeny.html > "$tmp/pred.html" && node .github/scripts/changelog.mjs guard "$tmp/pred.html" site/zmeny.html; }
help() { PR_BODY="$body" node .github/scripts/help-check.mjs "$tmp/zmeny.txt"; }
anchors() {
  # kotvy z main; program i e-maily na ně mohou odkazovat
  git worktree add -q --detach "$tmp/pred" origin/main &&
    node "$tmp/pred/.github/scripts/help-build.mjs" ids > "$tmp/kotvy.txt" &&
    node .github/scripts/help-build.mjs keeps "$tmp/kotvy.txt"
}
web() {
  # do kopie, sestavené stránky se necommitují
  cp -r site "$tmp/site" && node .github/scripts/help-build.mjs "$tmp/site" && node .github/scripts/site-translate.mjs "$tmp/site"
}

[ "$fix" ] || step "Vydané verze v seznamu změn beze změny" guard
step "Změna rozhraní má i změnu nápovědy" help
step "Odkazy na nápovědu platí dál" anchors
step "Nápověda a web se sestaví" web
step "Stejné číslo verze ve všech souborech" node .github/scripts/version.mjs
step "Texty přeložené do všech jazyků" node .github/scripts/translations.mjs --strict
step "Skripty" node --test ".github/scripts/*.test.mjs"
step "Ikony odpovídají zdrojům" node .github/scripts/icons.mjs
node .github/scripts/site-translate.mjs missing | grep -i "bez překladu" # jen upozornění

if changed '^app/' && ! changed '^app/node_modules'; then
  step "Rozhraní: typy" npm --prefix app run check
  step "Rozhraní: sestavení" npm --prefix app run build
  step "Rozhraní: testy logiky" node --test "app/src/**/*.test.mjs"
fi
if changed '^(crates/|app/src-tauri/|Cargo\.)'; then
  step "Rust: formátování" cargo fmt --all --check
  step "Rust: Clippy" cargo clippy --workspace --all-targets -- -D warnings
  step "Rust: testy" cargo test --workspace
fi

# Testy ovládání: změna jen uvnitř složek funkcí pustí testy těch funkcí a základní průchod programem,
# cokoli společného (jádro, hlavní okno, karta, strom …) celou sadu. Před vydáním běží vždy všechno.
program=$(grep -E '^(app|crates)/|^Cargo\.' "$tmp/zmeny.txt" | grep -vE '\.test\.ts$|^app/src/.*\.test\.mjs$|^app/tutorials/')
if [ -n "$program" ]; then
  all=; tests=$(cd app/e2e && ls smoke*.test.mjs menu-sync.test.mjs | sed 's/\.test\.mjs$//')
  while read -r f; do
    case "$f" in
      app/e2e/*.test.mjs) [ -f "$f" ] && tests+=$'\n'$(basename "$f" .test.mjs) ;;
      app/src/lib/features/*/*)
        name=$(echo "$f" | cut -d/ -f5)
        # testy té funkce: podle jména, jinak ty, které ji zmiňují; žádný takový = celá sada
        own=$(cd app/e2e && { ls "$name"*.test.mjs 2>/dev/null; grep -lE "features/$name\b" ./*.test.mjs; } | sed 's/^\.\///; s/\.test\.mjs$//')
        if [ -n "$own" ]; then tests+=$'\n'$own; else all=1; fi ;;
      *) all=1 ;;
    esac
  done <<< "$program"
  echo "→ Mění se program, ještě testy ovládání (napřed npm --prefix app run e2e:build):"
  if [ "$all" ]; then echo "   .github/scripts/e2e-all.sh"; else echo "   .github/scripts/e2e-all.sh $(echo "$tests" | sort -u | tr '\n' ' ')"; fi
fi
# Windows hned jen u toho, co se tam chová jinak (ukládání, zálohy, zámky, cesty, aktualizace, instalátor).
# Ostatní ověří společný běh na main před vydáním.
if changed '^(crates/atavia-core/src/(safety|outside|savepoint|open_marker|lock|sqlite|folder_export|media/(place|paths))|app/src-tauri/(Cargo\.toml|tauri\.conf\.json|nsis/|portable/|src/features/(open_marker|portable|updates|system|lock|folder_export|tree_copy|media_place)\.rs))'; then
  echo "→ Mění se ukládání, zálohy, aktualizace nebo instalátor: těsně před spojením pustit jednou na větvi i workflow Testy ovládání (Windows):"
  echo "   gh api -X POST repos/nethar/atavia/actions/workflows/e2e.yml/dispatches -f ref=$(git rev-parse --abbrev-ref HEAD)"
fi
[ ${#failed[@]} = 0 ] && echo "Všechno v pořádku." || { printf 'Neprošlo: %s\n' "${failed[@]}"; exit 1; }
