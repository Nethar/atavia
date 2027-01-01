// Smyšlená rodina pro ukázky videí na úvodní stránce (videos.test.mjs): osoba Anna Svobodová, pět úplných
// generací předků, jejich sourozenci a místa se souřadnicemi. Čísla jsou pokaždé stejná, rodina se tedy nemění.
import { data, names } from "../lang.mjs";

let seed = 7;
/** Opakovatelná „náhoda“: celé číslo od `a` do `b`. */
const pick = (a, b) => a + ((seed = (seed * 48271) % 2147483647) % (b - a + 1));
const one = (list) => list[pick(0, list.length - 1)];

const PLACES = {
  "Praha": [50.0755, 14.4378], "Brno": [49.1951, 16.6068], "Litomyšl": [49.872, 16.3105], "Tábor": [49.4144, 14.6578],
  "Strakonice": [49.2614, 13.9024], "Vyškov": [49.2775, 16.999], "Znojmo": [48.8555, 16.0488], "Polička": [49.7147, 16.2655],
  "Hradec Králové": [50.2092, 15.8328], "Prostějov": [49.4719, 17.1118], "Telč": [49.1842, 15.4528], "Kutná Hora": [49.9484, 15.2682],
  "Třebíč": [49.2149, 15.8817], "Písek": [49.3088, 14.1475], "Pardubice": [50.0343, 15.7812], "Olomouc": [49.5938, 17.2509],
  "Jihlava": [49.3961, 15.5912], "Chrudim": [49.9511, 15.7956], "Havlíčkův Brod": [49.6078, 15.5807], "Svitavy": [49.7559, 16.4683],
};
/** Příjmení rodů: po generacích vždy rod ženy, která do rodu přišla. */
const LINES = [
  ["Svoboda", "Svobodová"],
  ["Novák", "Nováková"],
  ["Marek", "Marková"], ["Doležal", "Doležalová"],
  ["Musil", "Musilová"], ["Růžička", "Růžičková"], ["Kučera", "Kučerová"], ["Horák", "Horáková"],
  ["Beneš", "Benešová"], ["Fiala", "Fialová"], ["Sedlák", "Sedláková"], ["Kolář", "Kolářová"],
  ["Pokorný", "Pokorná"], ["Urban", "Urbanová"], ["Kříž", "Křížová"], ["Vlček", "Vlčková"],
  ["Dušek", "Dušková"], ["Konečný", "Konečná"], ["Malý", "Malá"], ["Holub", "Holubová"],
  ["Čermák", "Čermáková"], ["Vaněk", "Vaňková"], ["Soukup", "Soukupová"], ["Bureš", "Burešová"],
  ["Říha", "Říhová"], ["Ševčík", "Ševčíková"], ["Tichý", "Tichá"], ["Kovář", "Kovářová"],
  ["Bláha", "Bláhová"], ["Kubát", "Kubátová"], ["Zeman", "Zemanová"], ["Šimek", "Šimková"],
];
const GIVEN = {
  M: ["Jan", "Josef", "František", "Jan", "Václav", "Karel", "Antonín", "Jan", "Vojtěch", "Tomáš", "Matěj"],
  F: ["Anna", "Marie", "Josefa", "Anna", "Kateřina", "Barbora", "Alžběta", "Anna", "Terezie", "Ludmila", "Františka"],
};

const people = [];
const families = [];
const add = (p) => people.push({ id: people.length + 1, events: [], ...p }) && people.at(-1);
const at = (tag, year, place, value = "") => ({ tag, year, place, value });

// předci: k-tá generace má 2^k osob, muž vždy před ženou
const FIXED = {
  "0:0": { given: "Anna", birth: 1983, place: "Praha" },
  "1:0": { given: "Jan", birth: 1951, place: "Brno", death: 2009, rest: "Praha" },
  "1:1": { given: "Rozálie", birth: 1955, place: "Tábor" },
  "2:0": { given: "Martin", birth: 1921, place: "Prostějov", death: 1978, rest: "Kutná Hora" },
  "2:1": { given: "Anežka", birth: 1927, place: "Prostějov", death: 2003, rest: "Brno" },
  "2:2": { given: "Jan", birth: 1925, place: "Tábor", death: 1996, rest: "Tábor" },
  "2:3": { given: "Kateřina", birth: 1930, place: "Strakonice", death: 2011, rest: "Tábor" },
  "3:0": { given: "Josef", birth: 1890, place: "Litomyšl", death: 1956, rest: "Prostějov" },
  "3:1": { given: "Rozálie", birth: 1896, place: "Vyškov", death: 1975, rest: "Prostějov" },
};
let row = [];
let women = 1;
for (let k = 0; k <= 5; k++) {
  const next = [];
  for (let j = 0; j < 2 ** k; j++) {
    const child = k ? row[j >> 1] : null;
    const sex = k && j % 2 === 0 ? "M" : "F";
    const fixed = FIXED[`${k}:${j}`] ?? {};
    const birth = fixed.birth ?? child.birth - (sex === "M" ? pick(26, 34) : pick(21, 27));
    // v místě narození dítěte žili rodiče; sami často přišli odjinud
    const place = fixed.place ?? (pick(0, 9) < 4 ? child.place : one(Object.keys(PLACES)));
    const death = "birth" in fixed ? fixed.death : birth + pick(56, 86);
    next.push(add({
      given: fixed.given ?? one(GIVEN[sex]), sex, birth, place, death, rest: fixed.rest ?? child?.place,
      line: !k ? 0 : sex === "M" ? child.line : women++, row: k,
    }));
  }
  if (k) {
    for (let j = 0; j < row.length; j++) families.push({ husband: next[2 * j], wife: next[2 * j + 1], children: [row[j]] });
  }
  row = next;
}
// sedmá generace jen u rodu Svobodů
const oldest = row[0];
families.push({
  husband: add({ given: "Matouš", sex: "M", birth: 1806, place: "Litomyšl", death: 1871, rest: oldest.place, line: 0 }),
  wife: add({ given: "Rozina", sex: "F", birth: 1811, place: "Polička", death: 1880, rest: oldest.place, line: 9 }),
  children: [oldest],
});

// sourozenci
const sibling = (f, given, sex, birth, death) =>
  f.children.push(add({ given, sex, birth, death, place: f.children[0].place, rest: f.children[0].place, line: f.husband.line }));
for (const f of families) {
  const [child] = f.children;
  if (child.row === 1 && child.line === 0) {
    sibling(f, "Věra", "F", 1952, 2015);
    sibling(f, "Pavel", "M", 1957, 2018);
  } else if (child.row >= 2 && child.row <= 4 && child.given !== "Martin") {
    for (let n = pick(0, 3); n > 0; n--) {
      const sex = one(["M", "F"]);
      const birth = child.birth + 2 * n + pick(0, 1);
      sibling(f, one(GIVEN[sex]), sex, birth, Math.min(birth + pick(50, 82), 2019));
    }
  }
}

// životní příběh: Martin Svoboda
const martin = people.find((p) => p.birth === 1921);
martin.events.push(
  at("BAPM", 1921, "Prostějov"),
  at("EDUC", 1936, "Olomouc", "průmyslová škola"),
  at("RESI", 1945, "Brno"),
  at("OCCU", 1951, "Brno", "strojní inženýr"),
);
const wedding = (f) =>
  f.husband === martin ? at("MARR", 1950, "Prostějov") : at("MARR", Math.min(...f.children.map((c) => c.birth)) - 1, f.wife.place);

const event = ({ tag, year, place, value }) => {
  const [lat, lon] = PLACES[place];
  return `1 ${tag}${value ? ` ${data(value)}` : ""}\n2 DATE ${year}\n2 PLAC ${place}\n3 MAP\n4 LATI N${lat}\n4 LONG E${lon}\n`;
};
const surname = (p) => LINES[p.line][p.sex === "M" ? 0 : 1];
for (const p of people) names.add(p.given).add(surname(p));
for (const place of Object.keys(PLACES)) names.add(place);

export const GEDCOM = [
  "0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n",
  ...people.map((p) =>
    `0 @I${p.id}@ INDI\n1 NAME ${p.given} /${surname(p)}/\n1 SEX ${p.sex}\n` +
    event(at("BIRT", p.birth, p.place)) + p.events.map(event).join("") + (p.death ? event(at("DEAT", p.death, p.rest)) : "") +
    families.map((f, n) => (f.children.includes(p) ? `1 FAMC @F${n}@\n` : f.husband === p || f.wife === p ? `1 FAMS @F${n}@\n` : "")).join("")),
  ...families.map((f, n) =>
    `0 @F${n}@ FAM\n1 HUSB @I${f.husband.id}@\n1 WIFE @I${f.wife.id}@\n${event(wedding(f))}` +
    f.children.map((c) => `1 CHIL @I${c.id}@\n`).join("")),
  "0 TRLR\n",
].join("");
