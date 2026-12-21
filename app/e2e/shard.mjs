// Spustí jednu z několika souběžných částí testů ovládání (CI):
//   node e2e/shard.mjs 2/3
// Soubory e2e/*.test.mjs se rozdělí podle naměřené délky (e2e/durations.json, sekundy
// včetně spuštění aplikace), ne podle počtu jako `node --test --test-shard`: jinak jedna
// část trvá o minutu i víc déle než ostatní. Soubor, který v durations.json chybí (nový
// test), se počítá jako medián. Časy stačí přibližně; přeměřit je jde z logů běhu v CI:
//   node ../.github/scripts/e2e-durations.mjs <id běhu workflow Testy ovládání>
// Bez argumentu spustí všechny soubory (totéž co npm run e2e). S --list jen vypíše rozdělení.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const files = readdirSync(here)
  .filter((f) => f.endsWith(".test.mjs"))
  .sort();

/** Rozdělí soubory do `count` částí s co nejpodobnějším součtem délek (nejdelší napřed). */
export function split(names, durations, count) {
  const known = names.map((f) => durations[f]).filter((d) => d > 0).sort((a, b) => a - b);
  const median = known.length ? known[Math.floor(known.length / 2)] : 1;
  const len = (f) => durations[f] ?? median;
  const order = [...names].sort((a, b) => len(b) - len(a) || a.localeCompare(b));
  const parts = Array.from({ length: count }, () => ({ total: 0, files: [] }));
  for (const f of order) {
    const part = parts.reduce((best, p) => (p.total < best.total ? p : best));
    part.files.push(f);
    part.total += len(f);
  }
  return parts;
}

const listOnly = process.argv.includes("--list");
const arg = process.argv.slice(2).find((a) => !a.startsWith("--"));
let selected = files;
if (arg) {
  const [index, count] = arg.split("/").map(Number);
  if (!(count >= 1 && index >= 1 && index <= count)) {
    console.error(`neplatná část „${arg}“, čekám např. 2/3`);
    process.exit(2);
  }
  const all = JSON.parse(readFileSync(path.join(here, "durations.json"), "utf8"));
  const durations = all[process.platform === "win32" ? "windows" : "linux"] ?? {};
  const parts = split(files, durations, count);
  parts.forEach((p, i) =>
    console.log(`část ${i + 1}/${count}: ${p.files.length} souborů, odhad ${Math.round(p.total)} s`),
  );
  selected = parts[index - 1].files.sort();
  console.log(`spouštím: ${selected.join(", ")}`);
}
if (listOnly) process.exit(0);

const result = spawnSync(
  process.execPath,
  ["--test", "--test-concurrency=1", "--test-timeout=120000", ...selected.map((f) => path.join(here, f))],
  { stdio: "inherit" },
);
process.exit(result.status ?? 1);
