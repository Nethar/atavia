import { test } from "node:test";
import assert from "node:assert/strict";
import { archivesOf, followArchive, noFilter, passes, sortSources } from "./sourceFilter.ts";

const none = { kinds: [], from: null, to: null, places: [], volume: "" };
const book = (id, title, scope = {}, more = {}) => ({ id, title, repository: "", document: "", records: 0, scope: { ...none, ...scope }, inferred: none, ...more });
const births = book(1, "Matrika N Telč 1880–1890", { kinds: ["birth"], from: 1880, to: 1890, places: ["Telč"] }, { repository: "MZA Brno", records: 3 });
const mixed = book(2, "Matrika NOZ Aš 1784–1830", { kinds: ["birth", "marriage", "death"], from: 1784, to: 1830, places: ["Aš"] }, { repository: "SOA Plzeň", records: 5 });
const doc = book(3, "Rodný list, Jan Dvořák 1885", {}, { document: "Rodný list", inferred: { ...none, kinds: ["birth"], from: 1885, to: 1885 } });
const other = book(4, "Kronika obce");
const all = [births, mixed, doc, other];
const ids = (f) => all.filter((s) => passes(s, { ...noFilter(), ...f })).map((s) => s.id);

test("filtry podle druhu, dokumentů, roku a archivu", () => {
  assert.deepEqual(ids({}), [1, 2, 3, 4]);
  assert.deepEqual(ids({ kinds: ["birth"] }), [1, 2]);
  assert.deepEqual(ids({ kinds: ["death", "document"] }), [2, 3]);
  assert.deepEqual(ids({ year: 1885 }), [1, 3]);
  assert.deepEqual(ids({ archive: "MZA Brno" }), [1]);
  assert.deepEqual(archivesOf(all, "cs"), ["MZA Brno", "SOA Plzeň"]);
});

test("řazení; prázdné údaje jsou na konci", () => {
  const by = (sort, recent) => sortSources(all, sort, "cs", recent).map((s) => s.id);
  assert.deepEqual(by("title"), [4, 1, 2, 3]);
  assert.deepEqual(by("years"), [2, 1, 3, 4]);
  assert.deepEqual(by("place"), [2, 1, 4, 3]);
  assert.deepEqual(by("archive"), [1, 2, 4, 3]);
  assert.deepEqual(by("records"), [2, 1, 4, 3]);
  assert.deepEqual(by("recent", new Map([[3, 0], [1, 1]])), [3, 1, 4, 2]);
});

test("filtr archivu jde za přejmenovaným archivem, zmizelý se zruší", () => {
  const renamed = { from: "MZA", to: "MZA Brno" };
  assert.equal(followArchive("MZA", ["MZA Brno", "SOA"], renamed), "MZA Brno");
  // starý název má ještě jiný pramen
  assert.equal(followArchive("MZA", ["MZA", "MZA Brno"], renamed), "MZA");
  assert.equal(followArchive("MZA", ["SOA"]), "");
  assert.equal(followArchive("SOA", ["SOA", "MZA Brno"], renamed), "SOA");
  assert.equal(followArchive("MZA", ["SOA"], { from: "MZA", to: "" }), "");
});
