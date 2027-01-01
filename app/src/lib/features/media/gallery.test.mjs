import { test } from "node:test";
import assert from "node:assert/strict";
import { FINE_FROM, entryOf, findMedia, ofPerson, parseQuery, personsFirst, yearGroups } from "./gallery.ts";

const person = (id, name) => ({ id, name, search: name.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase() });
const jan = person(1, "Jan Novák");
const petr = person(2, "Petr Horák");
const anna = person(3, "Anna Horáková");
const entry = (id, title, year, persons = [], eventYear = null) => entryOf({ id, title, year, comment: "", linked_path: null }, persons, eventYear);
const all = [
  entry(1, "Svatba", "asi 1931", [jan, petr]),
  entry(2, "Škola", "", [anna]),
  entry(3, "Křest 10", "", [jan], 1885),
  entry(4, "Křest 9", "1885", []),
  entry(5, "Dům", "1950", [jan, anna]),
];
const ids = (list) => list.map((e) => e.m.id);

test("hledání najde i osobu a slova jména nespojuje z různých lidí", () => {
  assert.deepEqual(ids(findMedia(all, ["horak"])), [1, 2, 5]);
  assert.deepEqual(ids(findMedia(all, ["petr", "horak"])), [1]);
  assert.deepEqual(ids(findMedia(all, ["horak", "svatba"])), [1]);
  assert.deepEqual(ids(findMedia(all, ["jan", "anna"])), [5], "společná fotka dvou lidí");
  assert.deepEqual(ids(findMedia(all, ["1885"])), [4]);
  assert.deepEqual(findMedia(all, ["nikdo"]), []);
  assert.deepEqual(personsFirst([jan, petr, anna], ["horak"]).map((p) => p.id), [2, 3, 1]);
});

test("skupiny podle let, bez roku na konci", () => {
  const shape = (total) => yearGroups(all, total, "cs").map((g) => [g.from, g.to, ids(g.items)]);
  assert.deepEqual(shape(5), [[null, 1900, [4, 3]], [1900, 1950, [1]], [1950, null, [5]], [null, null, [2]]]);
  assert.deepEqual(shape(FINE_FROM), [[1850, 1900, [4, 3]], [1900, 1950, [1]], [1950, 2000, [5]], [null, null, [2]]]);
});

test("soubory jedné osoby: u snímku s víc lidmi je první, u dvojice se pořadí nemění", () => {
  const person = (id) => ({ id, name: `Osoba ${id}`, search: `osoba ${id}` });
  const entry = (id, ...persons) => entryOf({ id, title: "", year: "", comment: "", linked_path: null }, persons.map(person), null);
  const shown = ofPerson([entry(1, 1, 2), entry(2, 3), entry(3, 1, 3, 2)], 2);
  assert.deepEqual(shown.map((e) => [e.m.id, e.persons.map((p) => p.id)]), [[1, [1, 2]], [3, [2, 1, 3]]]);
});

test("hledání podle rozmezí let a podle události, u které je soubor snímkem", () => {
  const scan = entryOf({ id: 6, title: "Sken", year: "", comment: "", linked_path: null }, [jan], 1926, [
    { label: "Sňatek svatba", year: 1926, place: "Litomyšl" },
    { label: "Narození", year: 1952, place: "" },
  ]);
  const list = [...all, scan, entry(7, "Album 1870–1880", ""), entry(8, "Léta", "1940–1948")];
  const find = (query) => {
    const { text, ranges } = parseQuery(query);
    return ids(findMedia(list, text.toLowerCase().split(/\s+/).filter(Boolean), ranges)).sort();
  };
  assert.deepEqual(find("1950–1960"), [5, 6]);
  assert.deepEqual(find("1950 - 1960"), [5, 6]);
  assert.deepEqual(find("1950-60"), [5, 6]);
  assert.deepEqual(find("1945-1947"), [8], "fotka s obdobím");
  assert.deepEqual(find("jan 1920–1930"), [6]);
  assert.deepEqual(find("1960–1950"), [5, 6], "prohozené roky");
  assert.deepEqual(find("1951-"), [6]);
  assert.deepEqual(find("1951-19"), [6], "nedopsaný konec");
  assert.deepEqual(find("-1900"), [4], "bez vlastního roku rozhoduje událost");
  assert.deepEqual(find("1870-1880"), [7], "rozmezí v názvu");
  assert.deepEqual(find("1926"), [6]);
  assert.deepEqual(find("svatba litomysl"), [6]);
  // datum ani pomlčka mezi slovy nejsou rozmezí
  for (const q of ["1950-05-12", "jan - novák", "svatba-1950"]) assert.deepEqual(parseQuery(q), { text: q, ranges: [] });
});
