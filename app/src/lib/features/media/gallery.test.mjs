import { test } from "node:test";
import assert from "node:assert/strict";
import { FINE_FROM, entryOf, findMedia, personsFirst, yearGroups } from "./gallery.ts";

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
