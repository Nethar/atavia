#!/usr/bin/env bash
# Prošel už tenhle stav programu testy ovládání na Windows? Hledá poslední úspěšné ruční běhy
# workflow Testy ovládání na main, po kterých v main nepřibyla změna programu. Vydání pak
# testy na Windows nepouští podruhé.
#
#   bash .github/scripts/windows-verified.sh [commit]    vypíše číslo běhu, nebo nic
#
# Potřebuje gh (GH_TOKEN) a GITHUB_REPOSITORY. Když se cokoli nepovede, nevypíše nic a testy běží.
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 0
repo="${GITHUB_REPOSITORY:-nethar/atavia}"
want=$(git rev-parse "${1:-HEAD}") || exit 0
gh api "repos/$repo/actions/workflows/e2e.yml/runs?branch=main&event=workflow_dispatch&status=success&per_page=5" \
  --jq '.workflow_runs[] | "\(.id) \(.head_sha)"' 2>/dev/null |
  while read -r id sha; do
    git cat-file -e "$sha^{commit}" 2>/dev/null || git fetch -q --depth=1 origin "$sha" 2>/dev/null || continue
    # stejný seznam jako v jobu version (nightly.yml): web, nápověda a seznam změn program nemění
    if git diff --quiet "$sha" "$want" -- . ':!site' ':!napoveda' ':!preklady' ':!changes' ':!*.md'; then
      echo "$id"
      break
    fi
  done
