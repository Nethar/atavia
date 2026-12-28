import { test } from "node:test";
import assert from "node:assert/strict";
import { reportedVersion, resolveStack } from "./stack.mjs";

test("verze z popisu", () => {
  assert.equal(reportedVersion("Dobrý den\nAtavia 2.1.28, Windows 11"), "2.1.28");
  assert.equal(reportedVersion("nic"), null);
});

test("místo ve zdroji", () => {
  // první segment: sloupec 0 → zdroj 0, řádek 4, sloupec 2
  const map = { version: 3, sources: ["../../src/lib/Karta.svelte"], names: [], mappings: "AAIE" };
  const out = resolveStack("Stopa:\n  a (chunks/A.js:1:5)\n  b (chunks/B.js:1:5)", (f) => (f === "chunks/A.js" ? map : null));
  assert.match(out, /a \(chunks\/A\.js:1:5\) {2}→ src\/lib\/Karta\.svelte:5:3/);
  assert.match(out, /B\.js:1:5\) {2}→ soubor v sestavení není/);
});
