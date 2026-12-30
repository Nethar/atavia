// Doplní do places.tsv maďarské a německé názvy slovenských obcí z Wikidat (licence CC0).
// GeoNames zná maďarský název jen asi u desetiny obcí, v matrikách do roku 1918 je přitom běžný.
//
// Použití: node gazetteer-hu.mjs <wikidata.csv> <places.tsv>   (soubor places.tsv přepíše)
// wikidata.csv je výsledek dotazu gazetteer-hu.rq na https://query.wikidata.org (CSV).
import { readFileSync, writeFileSync } from "node:fs";

const [csv, tsv] = process.argv.slice(2);

/** Řádky CSV včetně polí v uvozovkách. */
function parse(text) {
  const rows = [[""]];
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    const row = rows[rows.length - 1];
    if (quoted) {
      if (c !== '"') row[row.length - 1] += c;
      else if (text[i + 1] === '"') row[row.length - 1] += text[++i];
      else quoted = false;
    } else if (c === '"') quoted = true;
    else if (c === ",") row.push("");
    else if (c === "\n") rows.push([""]);
    else if (c !== "\r") row[row.length - 1] += c;
  }
  return rows.filter((r) => r.length > 1);
}

/** Vzdálenost v km (na malém území stačí rovina). */
const km = (a, b) => Math.hypot((a[0] - b[0]) * 111.2, (a[1] - b[1]) * 111.2 * Math.cos((a[0] * Math.PI) / 180));

const places = readFileSync(tsv, "utf8").replace(/\n$/, "").split("\n").map((l) => l.split("\t"));
const byName = new Map();
for (const p of places) {
  if (p[6] !== "SK" || p[3] === "region" || p[3] === "district") continue;
  byName.set(p[0], [...(byName.get(p[0]) ?? []), p]);
}

let added = 0;
let missing = 0;
const [head, ...rows] = parse(readFileSync(csv, "utf8"));
for (const r of rows) {
  const w = Object.fromEntries(head.map((h, i) => [h, r[i] ?? ""]));
  const point = w.c.match(/Point\(([\d.-]+) ([\d.-]+)\)/);
  if (!point || !w.sk) continue;
  const at = [Number(point[2]), Number(point[1])];
  // stejnojmenných obcí je víc: platí ta nejbližší do 8 km
  const place = (byName.get(w.sk.replace(/ \(.*\)$/, "")) ?? [])
    .map((p) => ({ p, d: km(at, [Number(p[1]), Number(p[2])]) }))
    .filter((x) => x.d < 8)
    .sort((a, b) => a.d - b.d || (a.p[3] === "part") - (b.p[3] === "part"))[0]?.p;
  if (!place) {
    missing++;
    continue;
  }
  const extra = place[8] ? place[8].split("|") : [];
  const names = new Set([place[0], ...extra.map((e) => e.split("~")[0])]);
  const found = [`${w.hu}~hu`, `${w.de}~de`, ...w.names.split("|")];
  for (const e of found) {
    const [raw, lang] = e.split("~");
    const name = raw.replace(/ \(.*\)$/, "").trim();
    if (!name || !["hu", "de"].includes(lang) || names.has(name) || /[\d,/|]/.test(name)) continue;
    names.add(name);
    extra.push(`${name}~${lang}`);
    added++;
  }
  place[8] = extra.slice(0, 12).join("|");
}
writeFileSync(tsv, places.map((p) => p.join("\t")).join("\n") + "\n");
console.log(`${added} názvů, ${missing} obcí nenalezeno`);
