import { test } from "node:test";
import assert from "node:assert/strict";
import { nextSort, parsePrefs, searcher, sortPersons } from "./rows.ts";

const person = (id, name, birth, birth_sort, birth_place, ident = "") => ({
  id, name, sex: "Male", ident, birth, birth_sort, birth_place,
  death: "", death_sort: null, death_place: "", residence: "", education: "", occupation: "",
});
// z jádra chodí osoby podle abecedy
const all = [
  person(1, "Petr Cimbura", "2.10.1905", 19051002, "Čejč", "I10"),
  person(2, "Jan Dvořák", "", null, "", "I9"),
  person(3, "Josef Horák", "asi 1852", 18520000, "Telč", "I2"),
  person(4, "Anna Malá", "12.2.1885", 18850212, "Telč", "I1"),
];
const ids = (list) => list.map((p) => p.id);
const by = (by, desc = false) => ids(sortPersons(all, { by, desc }, "cs"));

test("řazení podle sloupce; kdo údaj nemá, je na konci v obou směrech", () => {
  assert.deepEqual(by("name"), [1, 2, 3, 4]);
  assert.deepEqual(by("name", true), [4, 3, 2, 1]);
  assert.deepEqual(by("birth"), [3, 4, 1, 2]);
  assert.deepEqual(by("birth", true), [1, 4, 3, 2]);
  assert.deepEqual(by("birth_place"), [1, 3, 4, 2]);
  assert.deepEqual(by("birth_place", true), [3, 4, 1, 2]);
  assert.deepEqual(by("ident"), [4, 3, 2, 1]);
});

test("klepnutí na záhlaví", () => {
  const first = nextSort({ by: "name", desc: false }, "birth");
  assert.deepEqual(first, { by: "birth", desc: false });
  assert.deepEqual(nextSort(first, "birth"), { by: "birth", desc: true });
  assert.deepEqual(nextSort({ by: "birth", desc: true }, "name"), { by: "name", desc: false });
});

test("hledá se jen ve jménech a v zobrazených sloupcích", () => {
  const find = (columns, ...words) => {
    const match = searcher(all, columns);
    return ids(all.filter((p) => match(p, words)));
  };
  assert.deepEqual(find(["birth", "birth_place"], "telc"), [3, 4]);
  assert.deepEqual(find(["birth", "birth_place"], "telc", "1885"), [4]);
  assert.deepEqual(find(["birth"], "telc"), []);
  assert.deepEqual(find([], "horak"), [3]);
  assert.deepEqual(find(["ident"], "i10"), [1]);
  assert.deepEqual(find(["birth"]), [1, 2, 3, 4]);
});

test("uložená volba i dřívější řazení", () => {
  const columns = ["birth", "birth_place", "death", "death_place"];
  assert.deepEqual(parsePrefs(null), { view: "generations", sort: { by: "name", desc: false }, columns });
  assert.deepEqual(parsePrefs("{"), parsePrefs(null));
  assert.deepEqual(parsePrefs('{"order":"generations","columns":["death","ident"]}').columns, ["ident", "death"]);
  assert.deepEqual(parsePrefs('{"order":"alphabetical"}'), { view: "all", sort: { by: "name", desc: false }, columns });
  assert.deepEqual(parsePrefs('{"order":"chronological"}'), { view: "all", sort: { by: "birth", desc: false }, columns });
  const now = { view: "all", sort: { by: "death", desc: true }, columns: ["death"] };
  assert.deepEqual(parsePrefs(JSON.stringify(now)), now);
  assert.equal(parsePrefs('{"sort":{"by":"cokoli"}}').sort.by, "name");
});
