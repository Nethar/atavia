// Výšky čar k dětem u osoby s více svazky (childBars.ts).
import assert from "node:assert/strict";
import { test } from "node:test";
import { childBars } from "./childBars.ts";

test("čáry, které se nepotkají, zůstanou uprostřed", () => {
  assert.deepEqual(childBars([{ from: 100, kids: [20, 120] }, { from: 400, kids: [380, 500] }], 32, 20, 52), [32, 32]);
  assert.deepEqual(childBars([{ from: 100, kids: [20, 900] }, { from: 400, kids: [] }], 32, 20, 52), [32, 32]);
});

test("děti 1. svazku sahají pod 2. svazek: jeho čára vede výš", () => {
  assert.deepEqual(childBars([{ from: 100, kids: [20, 500] }, { from: 400, kids: [600, 700] }], 32, 20, 52), [37, 27]);
});

test("děti 2. svazku sahají pod 1. svazek: výš vede čára 1. svazku", () => {
  assert.deepEqual(childBars([{ from: 300, kids: [20, 60] }, { from: 500, kids: [120, 700] }], 32, 20, 52), [27, 37]);
});

test("tři čáry přes sebe mají tři výšky a vejdou se do mezery", () => {
  const bars = childBars([{ from: 100, kids: [0, 700] }, { from: 300, kids: [800, 900] }, { from: 600, kids: [1000] }], 32, 40, 52);
  assert.deepEqual(bars, [52, 46, 40]);
});
