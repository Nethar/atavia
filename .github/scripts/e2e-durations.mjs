// Přeměří délky souborů testů ovládání pro rozdělení do částí (app/e2e/shard.mjs).
//   node .github/scripts/e2e-durations.mjs <id běhu> [<id běhu> …]
// Stáhne logy úspěšných částí daných běhů workflow Testy ovládání (přes `gh api`),
// přiřadí výsledky testů k souborům podle názvu testu a zapíše do app/e2e/durations.json
// medián doby každého souboru (od konce předchozího souboru, tedy i se spuštěním aplikace).
// Soubory, které v logu nejsou, si ponechají dosavadní čas.
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const e2e = path.join(root, "app", "e2e");
const out = path.join(e2e, "durations.json");
const repo = process.env.GITHUB_REPOSITORY ?? "nethar/atavia";
const runs = process.argv.slice(2);
if (!runs.length) {
  console.error("použití: node .github/scripts/e2e-durations.mjs <id běhu> …");
  process.exit(2);
}

// název testu → soubor
const byName = new Map();
for (const f of readdirSync(e2e).filter((f) => f.endsWith(".test.mjs"))) {
  const src = readFileSync(path.join(e2e, f), "utf8");
  for (const m of src.matchAll(/\btest(?:\.\w+)?\(\s*(["'`])((?:\\.|(?!\1)[\s\S])*?)\1/g))
    byName.set(m[2].replace(/\\(["'`])/g, "$1"), f);
}
const fileOf = (name) => {
  if (byName.has(name)) return byName.get(name);
  // názvy s ${…}: shoda začátku
  for (const [k, f] of byName) if (k.includes("${") && name.startsWith(k.split("${")[0])) return f;
  return undefined;
};

const gh = (args) => execFileSync("gh", ["api", ...args], { encoding: "utf8", maxBuffer: 1 << 28 });
const samples = { windows: {}, linux: {} };
const time = (line) => Date.parse(line.slice(0, 23) + "Z");
for (const run of runs) {
  const jobs = JSON.parse(gh([`repos/${repo}/actions/runs/${run}/jobs?per_page=100`])).jobs;
  for (const job of jobs) {
    const m = /Ovládání \((Windows|Linux) /.exec(job.name);
    if (!m || job.conclusion !== "success") continue;
    const os = m[1].toLowerCase();
    let prev;
    for (const line of gh([`repos/${repo}/actions/jobs/${job.id}/logs`]).replace(/^\uFEFF/, "").split("\n")) {
      const body = line.slice(29);
      if (prev === undefined) {
        if (/##\[group\]Run .*(node|shard)/.test(line) && /e2e/.test(line)) prev = time(line);
        continue;
      }
      if (body.startsWith("# duration_ms")) break;
      const t = /^(?:not )?ok \d+ - (.*)/.exec(body);
      if (!t) continue;
      const f = fileOf(t[1].replace(/\\#/g, "#"));
      const now = time(line);
      // test, který už v souborech není: jeho čas se nepřičte k dalšímu souboru
      if (!f) {
        prev = now;
        continue;
      }
      (samples[os][f] ??= {})[job.id] = ((samples[os][f] ?? {})[job.id] ?? 0) + (now - prev) / 1000;
      prev = now;
    }
  }
}

const median = (xs) => xs.sort((a, b) => a - b)[Math.floor(xs.length / 2)];
const durations = JSON.parse(readFileSync(out, "utf8"));
for (const os of ["windows", "linux"]) {
  const next = { ...(durations[os] ?? {}) };
  for (const [f, byJob] of Object.entries(samples[os])) next[f] = Math.round(median(Object.values(byJob)));
  durations[os] = Object.fromEntries(Object.entries(next).sort(([a], [b]) => a.localeCompare(b)));
  console.log(`${os}: ${Object.keys(samples[os]).length} souborů změřeno`);
}
writeFileSync(out, JSON.stringify(durations, null, 2) + "\n");
