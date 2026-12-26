import { test } from "node:test";
import assert from "node:assert/strict";
import { nextSort, parseSort, sortMedia } from "./mediaSort.ts";

const item = (id, title, year, size, kind, persons) => ({ id, title, year, size, kind, persons, portraits: 0, citations: 0 });
const all = [
  item(1, "Škola", "asi 1931", 500, "photo", 3),
  item(2, "", "", 90000, "document", 0),
  item(3, "Dům 10", "1920–1925", null, "photo", 1),
  item(4, "Dům 2", "", 2000, "photo", 1),
  item(5, "Svatba", "1920", 2000, "document", 2),
];
const by = (sort) => sortMedia(all, parseSort(sort), "cs", (k) => ({ photo: "Fotka", document: "Dokument" })[k]).map((m) => m.id);

test("řazení souborů; prázdné údaje jsou na konci v obou směrech", () => {
  assert.deepEqual(by("title"), [4, 3, 5, 1, 2]);
  assert.deepEqual(by("title desc"), [1, 5, 3, 4, 2]);
  assert.deepEqual(by("year"), [3, 5, 1, 4, 2]);
  assert.deepEqual(by("year desc"), [1, 3, 5, 4, 2]);
  assert.deepEqual(by("size desc"), [2, 4, 5, 1, 3]);
  assert.deepEqual(by("size"), [1, 4, 5, 2, 3]);
  assert.deepEqual(by("kind"), [5, 2, 4, 3, 1]);
  assert.deepEqual(by("usage desc"), [1, 5, 4, 3, 2]);
});

test("klepnutí na sloupec a uložená volba", () => {
  assert.deepEqual(parseSort(null), { by: "title", desc: false });
  assert.deepEqual(parseSort("nic desc"), { by: "title", desc: false });
  const size = nextSort(parseSort(null), "size");
  assert.deepEqual(size, { by: "size", desc: true });
  assert.deepEqual(nextSort(size, "size"), { by: "size", desc: false });
  assert.deepEqual(nextSort(size, "year"), { by: "year", desc: false });
});
