// Kontrola překladů: texty rozhraní (i18n/*.ts a všechny soubory s localized({…}), tedy
// features/*/texts.ts, *Texts.ts …) a jádra (crates/atavia-core/src/i18n/*.rs) proti češtině.
// Chybějící text by se v programu ukázal česky, proto s --strict (v CI) skončí chybou.
// node .github/scripts/translations.mjs [--strict]
// Potřebuje nainstalované závislosti v app/ (rolldown z Vite).
import { mkdtempSync, readdirSync, readFileSync, appendFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const lib = join(root, "app/src/lib");
const LANGS = ["sk", "en", "de", "pl", "fr", "pt"];
// texty, které jsou ve všech jazycích stejné (zkratka, kód jazyka, jen parametry)
const SAME_EVERYWHERE = new Set(["map:osmShort", "media/viewerTexts:counter", "places:langPlaceholder", "sources:roleLine", "video:fileName", "video:lifeTitle"]);

// tvary množného čísla, které jazyk má (stejně jako plural_category v i18n/mod.rs)
const PLURALS = {
  cs: ["one", "few", "many"],
  sk: ["one", "few", "many"],
  pl: ["one", "few", "many"],
  en: ["one", "other"],
  de: ["one", "other"],
  fr: ["one", "other"],
  pt: ["one", "other"],
};

/** Klíče textů jádra i s tvary (#one …, @m …), i u položek na víc řádků. */
export function coreKeys(source) {
  return new Set([...source.matchAll(/\(\s*"([^"\s]+)",\s*"/g)].map((m) => m[1]));
}

/** Klíče a tvary, které jazyku proti češtině chybějí (program by místo nich ukázal češtinu). */
export function missingCore(cs, own, lang) {
  const missing = new Set();
  for (const key of cs) {
    // lidové názvy výročí má každý jazyk jen ty, které jeho tradice zná (bez náhrady češtinou)
    if (key.startsWith("wedding.")) continue;
    const base = key.split(/[#@]/)[0];
    if (own.has(base)) continue;
    if (key.includes("@") || key === base) {
      // tvary podle pohlaví: buď základní klíč, nebo všechny tři
      const bySex = ["m", "f", "u"].map((s) => `${base}@${s}`);
      if (bySex.every((k) => own.has(k))) continue;
    }
    if (key.includes("#")) {
      if (own.has(`${base}#other`) || own.has(`${base}#many`)) continue;
      for (const c of PLURALS[lang]) if (!own.has(`${base}#${c}`)) missing.add(`${base}#${c}`);
    } else if (!own.has(key)) {
      missing.add(key);
    }
  }
  return [...missing];
}

/** Cesty ke všem textům objektu („sekce.klíč“). */
export function leaves(o, prefix = "") {
  if (!o || typeof o !== "object" || Array.isArray(o)) return [prefix];
  return Object.entries(o).flatMap(([k, v]) => leaves(v, prefix ? `${prefix}.${k}` : k));
}

/** Jména konstant s texty (export const tx = localized({…})). */
export function localizedExports(source) {
  return [...source.matchAll(/^export const (\w+) = localized\b/gm)].map((m) => m[1]);
}

/** Cesty, které v překladu chybějí (klíče samy smějí mít tečku: "officiant.baptism"). */
export function missingTexts(cs, own) {
  const known = new Set(leaves(own ?? {}));
  return leaves(cs).filter((k) => !known.has(k));
}

/** Texty rozhraní ve všech jazycích: { main: { cs, sk … }, features: { název: { cs, sk … } } }; berou je odtud i snímky nápovědy (app/tutorials/lang.mjs). */
export async function uiSources() {
  const { build } = await import(pathToFileURL(join(root, "app/node_modules/rolldown/dist/index.mjs")).href);
  const dir = mkdtempSync(join(tmpdir(), "preklady-"));
  // [popis do výpisu, cesta, jméno exportu]
  const feats = readdirSync(lib, { recursive: true })
    .filter((f) => f.endsWith(".ts"))
    .sort()
    .flatMap((f) => {
      const file = join(lib, f);
      const name = relative(lib, file).replaceAll("\\", "/").replace(/^features\//, "").replace(/(\/texts)?\.ts$/, "");
      return localizedExports(readFileSync(file, "utf8")).map((x) => [name, file, x]);
    });
  const langs = ["cs", ...LANGS];
  writeFileSync(join(dir, "stub.mjs"), 'export const localized = (t) => t;\nexport const language = () => "cs";\nexport { pluralCs, pluralPl } from "PLURAL";\n');
  writeFileSync(
    join(dir, "entry.ts"),
    [
      ...feats.map(([, file, x], i) => `import { ${x} as t${i} } from ${JSON.stringify(file)};`),
      ...langs.map((l) => `import * as m_${l} from ${JSON.stringify(join(lib, "i18n", `${l}.ts`))};`),
      `export const features = {${feats.map(([name], i) => `${JSON.stringify(name)}: t${i}`).join(",")}};`,
      `export const main = {${langs.map((l) => `${l}: m_${l}`).join(",")}};`,
    ].join("\n"),
  );
  await build({
    input: join(dir, "entry.ts"),
    platform: "node",
    logLevel: "silent",
    output: { file: join(dir, "out.mjs"), format: "esm" },
    plugins: [
      {
        name: "stub",
        resolveId(id) {
          if (/^\$lib\/i18n$|\/index\.svelte$/.test(id)) return join(dir, "stub.mjs");
          if (/^PLURAL$|^\$lib\/i18n\/plural$|^\.\/plural$/.test(id)) return join(lib, "i18n/plural.ts");
          if (id.startsWith("$lib/")) return join(lib, id.slice(5)) + (id.endsWith(".ts") ? "" : ".ts");
          return null;
        },
      },
    ],
  });
  const m = await import(pathToFileURL(join(dir, "out.mjs")).href);
  const main = Object.fromEntries(langs.map((l) => [l, Object.values(m.main[l]).find((v) => v && typeof v === "object")]));
  return { main, features: m.features };
}

async function uiTexts() {
  const { main, features } = await uiSources();
  const missing = {};
  for (const l of LANGS) {
    const list = missingTexts(main.cs, main[l]).map((k) => `hlavní okno: ${k}`);
    for (const [f, t] of Object.entries(features)) {
      if (!t[l]) list.push(`${f}: celé okno (${leaves(t.cs).length} textů)`);
      else list.push(...missingTexts(t.cs, t[l]).filter((k) => !SAME_EVERYWHERE.has(`${f}:${k}`)).map((k) => `${f}: ${k}`));
    }
    missing[l] = list;
  }
  return missing;
}

function coreTexts() {
  const dir = join(root, "crates/atavia-core/src/i18n");
  const cs = coreKeys(readFileSync(join(dir, "cs.rs"), "utf8"));
  return Object.fromEntries(
    LANGS.map((l) => {
      const own = coreKeys(readFileSync(join(dir, `${l}.rs`), "utf8"));
      return [l, missingCore(cs, own, l).map((k) => `jádro: ${k}`)];
    }),
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const ui = await uiTexts();
  const core = coreTexts();
  let total = 0;
  const lines = ["## Chybějící překlady", "", "Chybějící text se v programu ukáže česky.", ""];
  for (const l of LANGS) {
    const list = [...ui[l], ...core[l]];
    total += list.length;
    lines.push(list.length ? `<details><summary><b>${l}</b>: ${list.length}</summary>\n\n${list.map((x) => `- ${x}`).join("\n")}\n</details>` : `**${l}**: vše přeloženo`);
  }
  const text = lines.join("\n");
  console.log(text);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, text + "\n");
  if (total) {
    const strict = process.argv.includes("--strict");
    console.log(`::${strict ? "error" : "notice"} title=Překlady::Chybí ${total} překladů, doplňte je do všech jazyků (seznam je ve výpisu a v souhrnu běhu)`);
    if (strict) process.exit(1);
  }
}
