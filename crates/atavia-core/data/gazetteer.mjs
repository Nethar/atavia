// Sestaví seznam obcí a jejich částí (Česko, Slovensko, zvlášť Polsko, Rakousko a Německo) se souřadnicemi z dat GeoNames
// (https://www.geonames.org, licence CC BY 4.0) pro hledání souřadnic bez internetu.
//
// Použití: node gazetteer.mjs <adresář> <výstup.tsv> [země…]      (výchozí CZ SK, pro places-pl.tsv PL, pro places-at.tsv AT, pro places-de.tsv DE)
// Adresář obsahuje CZ.txt a SK.txt (z export/dump/CZ.zip, SK.zip) a alt-CZ.txt, alt-SK.txt
// (z export/dump/alternatenames/CZ.zip a SK.zip, soubory CZ.txt a SK.txt přejmenované).
//
// Výstup: řádky „název \t šířka \t délka \t druh \t okres \t kraj \t stát \t obyvatel \t další názvy“.
// Název, okres a kraj jsou v úředním jazyce státu (čeština, slovenština). Další názvy jsou
// oddělené „|“, každý jako „název~jazyk~od~do“ (jazyk, roky mohou chybět); jen jazyky
// cs, sk, de, hu, pl, la a historické názvy.
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const [dir, out, ...wanted] = process.argv.slice(2);
const COUNTRIES = wanted.length ? wanted : ["CZ", "SK"];
const lines = (f) => readFileSync(path.join(dir, f), "utf8").split("\n").filter(Boolean).map((l) => l.split("\t"));
const LANGS = new Set(["cs", "sk", "de", "hu", "pl", "la"]);
const OFFICIAL = { CZ: "cs", SK: "sk", PL: "pl", AT: "de", DE: "de" };
/** Okres je v Německu o úroveň níž než jinde (nad ním je jen v některých zemích vládní obvod). */
const DISTRICT = { DE: "ADM3" };

/** Druh místa podle kódu GeoNames (kódy druhů z atavia_core::places::PLACE_KINDS). */
function kind(cls, code, country) {
  if (cls === "A") return code === "ADM1" ? "region" : code === (DISTRICT[country] ?? "ADM2") ? "district" : null;
  if (cls !== "P") return null;
  if (code === "PPLX") return "part";
  if (code === "PPLC" || code.startsWith("PPLA")) return "town";
  return "village";
}

const rows = [];
for (const country of COUNTRIES) {
  const official = OFFICIAL[country];
  // další názvy podle geonameid
  const alts = new Map();
  for (const a of lines(`alt-${country}.txt`)) {
    const [, id, lang, name, preferred, , colloquial, historic, from, to] = a;
    if (colloquial === "1" || !name || /^(https?:|[A-Z]{2,5}$|\d)/.test(name)) continue;
    if (!LANGS.has(lang) && historic !== "1") continue;
    if (!alts.has(id)) alts.set(id, []);
    alts.get(id).push({ name: name.trim(), lang, preferred: preferred === "1", historic: historic === "1", from: from || "", to: to || "" });
  }
  /** Úřední název: preferovaný v jazyce státu, jinak jakýkoli v jazyce státu, jinak název GeoNames. */
  const localName = (r) => {
    const list = (alts.get(r[0]) ?? []).filter((a) => a.lang === official && !a.historic);
    return (list.find((a) => a.preferred) ?? list[0])?.name ?? r[1];
  };
  const src = lines(`${country}.txt`);
  // úřední názvy krajů a okresů podle kódů
  const code = (r) => `${r[10]}.${DISTRICT[country] ? r[12] : r[11]}`;
  const admin1 = new Map();
  const admin2 = new Map();
  for (const r of src) {
    if (r[6] !== "A") continue;
    if (r[7] === "ADM1") admin1.set(r[10], localName(r));
    if (kind(r[6], r[7], country) === "district") admin2.set(code(r), localName(r));
  }
  for (const r of src) {
    const k = kind(r[6], r[7], country);
    if (!k) continue;
    const name = localName(r).trim();
    const seen = new Set([name]);
    const extra = [];
    for (const a of alts.get(r[0]) ?? []) {
      const key = `${a.name}~${a.lang}`;
      if (seen.has(a.name) && !a.from && !a.to) continue;
      if (seen.has(key)) continue;
      seen.add(key);
      seen.add(a.name);
      extra.push([a.name, a.lang, a.from, a.to].join("~").replace(/~+$/, ""));
    }
    rows.push([
      name,
      Number(r[4]).toFixed(5),
      Number(r[5]).toFixed(5),
      k,
      k === "region" || k === "district" ? "" : (admin2.get(code(r)) ?? ""),
      k === "region" ? "" : (admin1.get(r[10]) ?? ""),
      country,
      String(Number(r[14]) || 0),
      extra.slice(0, 12).join("|"),
    ]);
  }
}
rows.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : Number(b[7]) - Number(a[7])));
writeFileSync(out, rows.map((r) => r.join("\t")).join("\n") + "\n");
console.log(`${rows.length} míst`);
