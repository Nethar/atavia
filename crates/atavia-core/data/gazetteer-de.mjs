// Sjednotí v places-at.tsv a places-de.tsv názvy okresů a spolkových zemí („Bezirk Zwettl“, „Landkreis Passau“,
// „Bayern“) a vyřadí další názvy, které jsou jen přepisem německého („Muenchen“). S prvním souborem CSV
// doplní do places-at.tsv české a maďarské názvy rakouských obcí z Wikidat (licence CC0).
//
// Použití: node gazetteer-de.mjs <places-at.tsv | places-de.tsv> [wikidata.csv]   (soubor .tsv přepíše)
// wikidata.csv je výsledek dotazu gazetteer-at.rq na https://query.wikidata.org.
import { readFileSync, writeFileSync } from "node:fs";
import { km, parse } from "./gazetteer-csv.mjs";

const [tsv, csv] = process.argv.slice(2);
const places = readFileSync(tsv, "utf8").replace(/\n$/, "").split("\n").map((l) => l.split("\t"));

const REGIONS = { "Bundesland Wien": "Wien", "Land Salzburg": "Salzburg", "Land Berlin": "Berlin", "Freie Hansestadt Bremen": "Bremen", "Freie und Hansestadt Hamburg": "Hamburg" };
const region = (s) => REGIONS[s] ?? s;

/** Rakouské okresy, které v GeoNames nejsou zapsané slovem Bezirk, a města s právy okresu. */
const AT_CITY = new Set(["Eisenstadt", "Graz", "Innsbruck", "Klagenfurt am Wörthersee", "Krems an der Donau", "Linz", "Rust", "Salzburg", "St. Pölten", "Steyr", "Villach", "Waidhofen an der Ybbs", "Wels", "Wien", "Wiener Neustadt"]);
const AT_FIXED = { "Bezirk Kitzbuehel": "Bezirk Kitzbühel", Mittelburgenland: "Bezirk Oberpullendorf", Osttirol: "Bezirk Lienz" };
function austrian(s) {
  const city = s.replace(/^Stadt | Stadt$/g, "");
  if (AT_CITY.has(city) && !s.startsWith("Politischer")) return `Stadt ${city}`;
  const plain = s.replace(/^Politischer /, "");
  return AT_FIXED[plain] ?? (plain.startsWith("Bezirk ") ? plain : `Bezirk ${plain}`);
}
const DE_FIXED = {
  "Berlin, Stadt": "Stadt Berlin",
  "Hamburg, Freie und Hansestadt": "Stadt Hamburg",
  "Hanse- und Universitätsstadt Rostock": "Stadt Rostock",
  "Stadtgemeinde Bremen": "Stadt Bremen",
  "Landkreis Heidekreis": "Heidekreis",
  "Altenburger Land": "Landkreis Altenburger Land",
  "Mecklenburgische Seenplatte": "Landkreis Mecklenburgische Seenplatte",
  "Ludwigslust-Parchim": "Landkreis Ludwigslust-Parchim",
  Nordwestmecklenburg: "Landkreis Nordwestmecklenburg",
  "Nürnberger Land": "Landkreis Nürnberger Land",
  Oberhavel: "Landkreis Oberhavel",
  "Rotenburg (Wümme)": "Landkreis Rotenburg (Wümme)",
  Südwestpfalz: "Landkreis Südwestpfalz",
  "Vorpommern-Greifswald": "Landkreis Vorpommern-Greifswald",
  "Vorpommern-Rügen": "Landkreis Vorpommern-Rügen",
  Zwickau: "Landkreis Zwickau",
};
const german = (s) =>
  DE_FIXED[s] ?? (/^(Landkreis|Kreis|Region|Regionalverband|Städteregion|Stadt) |[Kk]reis( |$)/.test(s) && !/^(Kreisfreie Stadt|Stadtkreis) /.test(s) ? s : `Stadt ${s.replace(/^(Kreisfreie Stadt|Stadtkreis) /, "")}`);

const ascii = (s) => s.toLowerCase().replace(/ä/g, "ae").replace(/ö/g, "oe").replace(/ü/g, "ue").replace(/ß/g, "ss").replace(/\bst\. ?/g, "sankt ").replace(/[^a-z]/g, "");
const district = (s, country) => (country === "AT" ? austrian(s) : german(s));
const byName = new Map();
for (const p of places) {
  p[4] = p[4] && district(p[4], p[6]);
  p[5] = region(p[5]);
  if (p[3] === "region") p[0] = region(p[0]);
  if (p[3] === "district") p[0] = district(p[0], p[6]);
  p[8] = p[8].split("|").filter((n) => n && ascii(n.split("~")[0]) !== ascii(p[0])).join("|");
  if (p[3] !== "region" && p[3] !== "district") for (const k of [ascii(p[0])]) byName.set(k, [...(byName.get(k) ?? []), p]);
}

let added = 0;
if (csv) {
  const [head, ...rows] = parse(readFileSync(csv, "utf8"));
  for (const r of rows) {
    const w = Object.fromEntries(head.map((h, i) => [h, r[i] ?? ""]));
    const point = w.c.match(/Point\(([\d.-]+) ([\d.-]+)\)/);
    if (!point) continue;
    const at = [Number(point[2]), Number(point[1])];
    const place = (byName.get(ascii(w.de)) ?? []).map((p) => ({ p, d: km(at, [Number(p[1]), Number(p[2])]) })).filter((x) => x.d < 6).sort((a, b) => a.d - b.d)[0]?.p;
    if (!place) continue;
    const extra = place[8] ? place[8].split("|") : [];
    const names = new Set([place[0], ...extra.map((e) => e.split("~")[0])].map(ascii));
    for (const name of w.names.split("|").map((n) => n.replace(/ \(.*\)$/, "").trim())) {
      // „Sankt Georgen u Salcburku“ není skutečný český název
      if (names.has(ascii(name)) || /^(Sankt|Bad) |[\d/]/.test(name) || ascii(w.de).startsWith(ascii(name))) continue;
      names.add(ascii(name));
      extra.push(`${name}~${w.l}`);
      added++;
    }
    place[8] = extra.slice(0, 12).join("|");
  }
}
writeFileSync(tsv, places.map((p) => p.join("\t")).join("\n") + "\n");
console.log(`${places.length} míst, ${added} doplněných názvů`);
