import { test } from "node:test";
import assert from "node:assert/strict";
import { SECTIONS, completeLayout, defaultLayout, moveSection } from "./sections.ts";

const all = [...SECTIONS].sort();

test("výchozí rozložení obsahuje každý oddíl právě jednou", () => {
  for (const columns of [1, 2, 3])
    for (const inline of [true, false]) assert.deepEqual(defaultLayout(columns, inline).flat().sort(), all);
});

test("uložené rozložení se doplní o chybějící oddíly a zbaví neznámých a zdvojených", () => {
  const base = defaultLayout(2);
  const layout = completeLayout([["events", "person", "events", "xyz"], ["media", "parents"]], base);
  assert.deepEqual(layout.flat().sort(), all);
  assert.deepEqual(layout[0].slice(0, 2), ["events", "periods"]);
  assert.ok(layout[1].indexOf("unions") === layout[1].indexOf("parents") + 1);
  assert.equal(completeLayout(null, base), base);
  assert.equal(completeLayout([["person"]], base), base);
  assert.equal(completeLayout(["person", 1], base), base);
});

test("přesun oddílu do jiného sloupce, na konec a v rámci sloupce", () => {
  const base = defaultLayout(3);
  assert.deepEqual(moveSection(base, "media", 1, null)[1], ["events", "periods", "media"]);
  assert.deepEqual(moveSection(base, "media", 1, "events")[1], ["media", "events", "periods"]);
  assert.deepEqual(moveSection(base, "periods", 1, "events")[1], ["periods", "events"]);
  assert.deepEqual(moveSection(base, "media", 1, null).flat().sort(), all);
  assert.deepEqual(base, defaultLayout(3));
});
