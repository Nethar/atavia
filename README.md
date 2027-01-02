# Atavia 2

Program pro tvorbu a správu rodokmenů pro Windows, macOS a Linux (dříve
Ancestry 2). Nástupce
programu Ancestry 1.0 (Borland C++Builder, jen Windows), napsaný znovu od
základu.

> Stav: kostra projektu. Program zatím nic neumí.

## Technologie

- **Tauri 2**: nativní aplikace pro všechny tři systémy z jednoho kódu.
- **Rust** (`crates/atavia-core`): datový model, soubor `.atavia` (SQLite; dřívější `.ancestry` je týž formát),
  importy a exporty, generování PDF. Nezávislé na uživatelském rozhraní.
- **Svelte + TypeScript** (`app/`): uživatelské rozhraní.

## Struktura

```
crates/atavia-core/   jádro (knihovna v Rustu) a jeho testy
app/                    uživatelské rozhraní (SvelteKit)
app/src-tauri/          desktopová aplikace (Tauri), propojuje UI s jádrem
.github/workflows/      vydání (testy a sestavení, spouští se ručně) a web
.github/scripts/        kontroly před spojením PR (pr-check.sh, e2e-all.sh)
```

## Spuštění na Macu

Jednorázová příprava:

1. Nainstalujte Xcode Command Line Tools: `xcode-select --install`
2. Nainstalujte Rust: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
3. Nainstalujte Node.js 22 nebo novější, např. z [nodejs.org](https://nodejs.org) nebo `brew install node`.

Spuštění vývojové verze:

```sh
cd app
npm install
npm run tauri dev
```

Testy jádra: `cargo test --workspace` v kořeni repozitáře.

## Vydání

Workflow Vydání (`nightly.yml`) se spouští ručně (Actions → „Vydání“ → „Run workflow“).
Pustí testy (na Windows jen tehdy, když stejný stav programu ještě neprošel workflow Testy ovládání na `main`) a sestaví aplikaci pro všechny systémy z posledního stavu větve `main`, tedy se vším,
co se od minulé verze spojilo, a nahraje ji do vydání `nightly` v GitHub Releases.
Samotné spojení do `main` nic nevydává. Jiná vydání nejsou. Web ze složky `site/`
nasazuje až vydání, takže nápověda odpovídá vydané verzi (samostatně jde spustit
workflow Web ručně).

Soubory pro macOS jde sestavit i na vlastním Macu: současně s Vydáním (nebo před ním) pustit
`node .github/scripts/mac-release.mjs`. Vydání si je převezme, jsou-li ze stejného kódu a mají platný
podpis; jinak je sestaví samo. `--nanecisto` všechno vyzkouší bez nahrání. Potřebuje podpisový klíč
v `~/.tauri` a jednou přihlášení `gh auth login`.

Číslo verze má tvar `2.x.y`; `y` zvyšuje automat při každém vydání
(`node .github/scripts/version.mjs bump` v `nightly.yml`). Vydání, web i program
ukazují totéž číslo, takže každou změnu jde dohledat podle verze.

## Aktualizace

Aplikace při spuštění hledá novou verzi v `latest.json` vydání `nightly` a nabídne
aktualizaci. Aktualizace jsou podepsané klíčem z `npx tauri signer generate`;
soukromý klíč a heslo jsou v secrets repozitáře (`TAURI_SIGNING_PRIVATE_KEY`,
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), veřejný klíč v `tauri.conf.json`.
Lokální `npm run tauri build` proto potřebuje tyto proměnné prostředí;
`npm run tauri dev` je nepotřebuje.

## Licence

[GPL-3.0-or-later](LICENSE). © Martin "Nethar" Doležal
