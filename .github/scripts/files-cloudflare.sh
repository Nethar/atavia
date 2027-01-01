#!/usr/bin/env bash
# Soubory ke stažení v úložišti Cloudflare R2; z webu je vydává .github/cloudflare/functions/soubory.
#   files-cloudflare.sh bucket                    založí úložiště, když ještě není
#   files-cloudflare.sh samples                   doplní nové a změněné soubory z vydání „ukazky“
#   files-cloudflare.sh release <verze> <json>    nahraje soubory verze z vydání „nightly“, stáhne je zpátky
#                                                 přes web, porovná otisky a teprve pak zapíše jejich seznam
#   files-cloudflare.sh prune <verze>             odstraní starší verze (ne jejich počty); tuto a jednu předchozí nechá
# Proměnné CLOUDFLARE_API_TOKEN, CLOUDFLARE_ACCOUNT_ID a GH_TOKEN; FILES_BASE = adresa souborů (pro zkoušku).
set -euo pipefail
bucket=atavia-soubory
base="${FILES_BASE:-https://atavia.nethar.cz/soubory}"
repo="${GITHUB_REPOSITORY:-nethar/atavia}"
work=/tmp/atavia-soubor # každý soubor přepíše předchozí

# Přihlášení k S3 rozhraní úložiště: id tokenu a otisk jeho hodnoty.
AWS_ACCESS_KEY_ID="$(curl -fsS --retry 3 -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" \
  https://api.cloudflare.com/client/v4/user/tokens/verify | jq -r .result.id)"
AWS_SECRET_ACCESS_KEY="$(printf %s "$CLOUDFLARE_API_TOKEN" | sha256sum | cut -d' ' -f1)"
if [ -n "${GITHUB_ACTIONS:-}" ]; then echo "::add-mask::$AWS_ACCESS_KEY_ID"; echo "::add-mask::$AWS_SECRET_ACCESS_KEY"; fi
export AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_DEFAULT_REGION=auto
export AWS_REQUEST_CHECKSUM_CALCULATION=when_required AWS_RESPONSE_CHECKSUM_VALIDATION=when_required
r2() { aws --endpoint-url "https://$CLOUDFLARE_ACCOUNT_ID.r2.cloudflarestorage.com" "$@"; }

sha() { sha256sum "$1" | cut -d' ' -f1; }

# Soubory vydání $1, jejichž název odpovídá $2: „název otisk“ po řádcích.
assets() {
  gh api "repos/$repo/releases/tags/$1" --jq '.assets[] | "\(.name) \(.digest // "" | sub("^sha256:"; ""))"' | grep -E "$2"
}

# Nahraje do složky $2 soubory vydání $1 ze seznamu $3; co už tam se stejným otiskem je, přeskočí.
copy_release() {
  local name digest have got
  while read -r name digest; do
    have="$(r2 s3api head-object --bucket "$bucket" --key "$2/$name" --query Metadata.sha256 --output text 2>/dev/null || true)"
    if [ -n "$digest" ] && [ "$have" = "$digest" ]; then continue; fi
    gh release download "$1" --repo "$repo" --pattern "$name" --output "$work" --clobber
    got="$(sha "$work")"
    if [ -n "$digest" ] && [ "$got" != "$digest" ]; then echo "::error::$name: jiný otisk než ve vydání"; return 1; fi
    r2 s3 cp "$work" "s3://$bucket/$2/$name" --metadata "sha256=$got" --content-type application/octet-stream --only-show-errors
    echo "Nahráno $2/$name"
  done <<<"$3"
}

case "${1:-}" in
  bucket)
    r2 s3api head-bucket --bucket "$bucket" 2>/dev/null || r2 s3api create-bucket --bucket "$bucket" >/dev/null
    ;;
  samples)
    files="$(assets ukazky '^[a-z0-9-]+(\.atavia|\.pdf|\.zip) ')"
    copy_release ukazky ukazky "$files"
    ;;
  release)
    version="$2"; out="$3"
    # jen soubory této verze, bez podpisů (jsou v latest.json) a bez kopií pro aktualizace
    files="$(assets nightly "^Atavia[^ ]*[_-]${version//./\\.}[_-][^ ]*(\.exe|\.zip|\.dmg|\.app\.tar\.gz|\.AppImage|\.deb|\.rpm) ")"
    copy_release nightly verze "$files"
    list='[]'
    while read -r name digest; do
      curl -fsSL --retry 5 --retry-all-errors -o "$work" "$base/verze/$name?kontrola"
      if [ "$(sha "$work")" != "$digest" ]; then echo "::error::$name se z webu stáhl jinak"; exit 1; fi
      list="$(jq -c --arg n "$name" --argjson s "$(stat -c %s "$work")" --arg u "$base/verze/$name" \
        '. + [{name: $n, size: $s, url: $u}]' <<<"$list")"
    done <<<"$files"
    jq -n --arg v "$version" --arg d "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --argjson f "$list" \
      '{version: $v, date: $d, files: $f}' > "$out"
    echo "Ověřeno $(jq length <<<"$list") souborů verze $version"
    ;;
  prune)
    keys="$(r2 s3api list-objects-v2 --bucket "$bucket" --prefix verze/ --query 'Contents[].[Key]' --output text | grep '^verze/')"
    versions="$(grep -oE '[_-][0-9]+\.[0-9]+\.[0-9]+[_-]' <<<"$keys" | tr -d '_-' | sort -uV)"
    # starší než vydaná verze, bez té nejnovější z nich
    old="$(printf '%s\n%s\n' "$versions" "$2" | sort -uV | sed "/^${2//./\\.}\$/,\$d" | sed '$d')"
    for v in $old; do
      grep -E "[_-]${v//./\\.}[_-]" <<<"$keys" | while read -r key; do
        r2 s3api delete-object --bucket "$bucket" --key "$key" >/dev/null
        echo "Odstraněno $key"
      done
    done
    ;;
  *) echo "Použití: files-cloudflare.sh bucket | samples | release <verze> <json> | prune <verze>"; exit 1 ;;
esac
