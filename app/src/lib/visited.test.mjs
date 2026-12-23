// Historie procházení po smazání osob (spouští CI: node --test "app/src/**/*.test.mjs").
import { test } from "node:test";
import assert from "node:assert/strict";
import { pruneVisited } from "./visited.ts";

const without = (...gone) => (id) => !gone.includes(id);

test("smazaná vybraná osoba: návrat na naposledy zobrazenou", () => {
  assert.deepEqual(pruneVisited({ ids: [1, 2, 3], roots: [1, 1, 3], pos: 2 }, without(3)), { ids: [1, 2], roots: [1, 1], pos: 1 });
  assert.deepEqual(pruneVisited({ ids: [1, 2, 3], roots: [1, 2, 3], pos: 2 }, without(2, 3)), { ids: [1], roots: [1], pos: 0 });
});

test("bez předchozí osoby se jde na nejbližší další", () => {
  assert.deepEqual(pruneVisited({ ids: [1, 2, 3], roots: [1, 2, 3], pos: 0 }, without(1)), { ids: [2, 3], roots: [2, 3], pos: 0 });
});

test("smazaná jiná osoba nechá pozici na téže osobě a nezdvojí ji", () => {
  assert.deepEqual(pruneVisited({ ids: [1, 2, 1, 3], roots: [1, 2, 5, 3], pos: 2 }, without(2)), { ids: [1, 3], roots: [5, 3], pos: 0 });
});

test("když nezbyde nikdo, je historie prázdná", () => {
  assert.deepEqual(pruneVisited({ ids: [1], roots: [1], pos: 0 }, without(1)), { ids: [], roots: [], pos: -1 });
});
