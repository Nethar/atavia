// Přehled chybějících překladů: texty rozhraní (i18n/*.ts, features/*/texts.ts) a jádra
// (crates/atavia-core/src/i18n/*.rs) proti češtině. Chybějící text se v programu ukáže česky,
// proto přehled CI nezastaví, jen ho vypíše do souhrnu běhu (a s --strict skončí chybou).
// node .github/scripts/translations.mjs [--strict]
// Potřebuje nainstalované závislosti v app/ (rolldown z Vite).
import { existsSync, mkdtempSync, readdirSync, readFileSync, appendFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const lib = join(root, "app/src/lib");
const LANGS = ["sk", "en", "de", "pl", "fr", "pt"];
// texty, které jsou ve všech jazycích stejné (zkratka, kód jazyka, jen parametry)
const SAME_EVERYWHERE = new Set(["map:osmShort", "places:langPlaceholder", "sources:roleLine", "video:fileName", "video:lifeTitle"]);

/** Klíče textů jádra (bez tvarů #… a @…), i u položek na víc řádků. */
export function coreKeys(source) {
  return new Set([...source.matchAll(/\(\s*"([a-z0-9_.]+)(?:[#@][a-z]+)?",/g)].map((m) => m[1]));
}

/** Cesty ke všem textům objektu („sekce.klíč“). */
export function leaves(o, prefix = "") {
  if (!o || typeof o !== "object" || Array.isArray(o)) return [prefix];
  return Object.entries(o).flatMap(([k, v]) => leaves(v, prefix ? `${prefix}.${k}` : k));
}

const has = (o, path) => path.split(".").reduce((x, k) => (x == null ? undefined : x[k]), o) !== undefined;

async function uiTexts() {
  const { build } = await import(pathToFileURL(join(root, "app/node_modules/rolldown/dist/index.mjs")).href);
  const dir = mkdtempSync(join(tmpdir(), "preklady-"));
  const feats = readdirSync(join(lib, "features")).filter((d) => existsSync(join(lib, "features", d, "texts.ts")));
  const langs = ["cs", ...LANGS];
  writeFileSync(join(dir, "stub.mjs"), 'export const localized = (t) => t;\nexport const language = () => "cs";\nexport { pluralCs, pluralPl } from "PLURAL";\n');
  writeFileSync(
    join(dir, "entry.ts"),
    [
      ...feats.map((f, i) => `import { tx as t${i} } from ${JSON.stringify(join(lib, "features", f, "texts.ts"))};`),
      ...langs.map((l) => `import * as m_${l} from ${JSON.stringify(join(lib, "i18n", `${l}.ts`))};`),
      `export const features = {${feats.map((f, i) => `${JSON.stringify(f)}: t${i}`).join(",")}};`,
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
  const missing = {};
  for (const l of LANGS) {
    const list = leaves(main.cs).filter((k) => !has(main[l], k)).map((k) => `hlavní okno: ${k}`);
    for (const [f, t] of Object.entries(m.features)) {
      if (!t[l]) list.push(`${f}: celé okno (${leaves(t.cs).length} textů)`);
      else list.push(...leaves(t.cs).filter((k) => !has(t[l], k) && !SAME_EVERYWHERE.has(`${f}:${k}`)).map((k) => `${f}: ${k}`));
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
      return [l, [...cs].filter((k) => !own.has(k)).map((k) => `jádro: ${k}`)];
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
  if (total) console.log(`::notice title=Překlady::Chybí ${total} překladů (podrobnosti v souhrnu běhu)`);
  if (process.argv.includes("--strict") && total) process.exit(1);
}
