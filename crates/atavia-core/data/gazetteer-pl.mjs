// Doplní do places-pl.tsv německé názvy polských míst z Wikidat (licence CC0) a sjednotí názvy
// okresů a vojvodství („powiat raciborski“, „województwo śląskie“). V matrikách pruského záboru,
// Slezska, Pomořanska a východního Pruska je německý název běžný a GeoNames ho zná jen zřídka.
//
// Použití: node gazetteer-pl.mjs <popisky.csv> <dalsi.csv> <places-pl.tsv>   (soubor places-pl.tsv přepíše)
// Oba soubory CSV jsou výsledky dotazů z gazetteer-pl.rq na https://query.wikidata.org.
import { readFileSync, writeFileSync } from "node:fs";
import { km, parse } from "./gazetteer-csv.mjs";

const [labels, others, tsv] = process.argv.slice(2);
const places = readFileSync(tsv, "utf8").replace(/\n$/, "").split("\n").map((l) => l.split("\t"));

const plain = (s) => s.replace(/ \(.*\)$/, "").trim();
// okresy, u kterých má GeoNames v polštině chybný název
const FIXED = { "Wieruszów County": "powiat wieruszowski", "język kaszubski": "powiat lęborski", "Wysoczyzna Białostocka": "miasto Białystok" };
/** Okres malými písmeny; město s právy okresu má v GeoNames jen svůj název. */
const district = (s) => FIXED[s] ?? (/^powiat (?!miasto )/i.test(s) ? s.toLowerCase() : `miasto ${s.replace(/^powiat miasto /i, "")}`);
const byName = new Map();
for (const p of places) {
  p[4] = p[4] && district(p[4]);
  p[5] = p[5].replace(/^W/, "w");
  if (p[3] === "region") p[0] = p[0].replace(/^W/, "w");
  if (p[3] === "district") p[0] = district(p[0]);
  else if (p[3] !== "region") byName.set(p[0], [...(byName.get(p[0]) ?? []), p]);
}

let added = 0;
let missing = 0;
for (const file of [labels, others]) {
  const [head, ...rows] = parse(readFileSync(file, "utf8"));
  for (const r of rows) {
    const w = Object.fromEntries(head.map((h, i) => [h, r[i] ?? ""]));
    const point = w.c.match(/Point\(([\d.-]+) ([\d.-]+)\)/);
    if (!point) continue;
    const at = [Number(point[2]), Number(point[1])];
    // stejnojmenných míst jsou desítky: platí to nejbližší do 4 km
    const place = (byName.get(plain(w.pl)) ?? [])
      .map((p) => ({ p, d: km(at, [Number(p[1]), Number(p[2])]) }))
      .filter((x) => x.d < 4)
      .sort((a, b) => a.d - b.d || (a.p[3] === "part") - (b.p[3] === "part"))[0]?.p;
    if (!place) {
      missing++;
      continue;
    }
    const extra = place[8] ? place[8].split("|") : [];
    const names = new Set([place[0], ...extra.map((e) => e.split("~")[0])]);
    for (const raw of (w.de || w.names).split("|")) {
      // „Reinfeld, Kreis Belgard“ a „Reinfeld (Pommern)“ jsou jen upřesnění téhož názvu
      const name = plain(raw).split(",")[0].trim();
      if (name.length < 3 || names.has(name) || /[\d/|~]/.test(name) || /[ąćęłńóśźż]/i.test(name)) continue;
      names.add(name);
      extra.push(`${name}~de`);
      added++;
    }
    place[8] = extra.slice(0, 12).join("|");
  }
}
writeFileSync(tsv, places.map((p) => p.join("\t")).join("\n") + "\n");
console.log(`${added} názvů, ${missing} míst nenalezeno`);
