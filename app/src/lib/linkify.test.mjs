import assert from "node:assert/strict";
import { test } from "node:test";
import { linkAt, linksIn } from "./linkify.ts";

test("odkazy: každá adresa jednou, bez https:// a tečky za větou", () => {
  const text = "Viz https://example.org/a. A www.example.org, znovu https://example.org/a a [matrika](https://example.org/m).";
  assert.deepEqual(linksIn(text), [
    { url: "https://example.org/a", label: "example.org/a" },
    { url: "https://www.example.org", label: "www.example.org" },
    { url: "https://example.org/m", label: "matrika" },
  ]);
  assert.deepEqual(linksIn("bez adresy"), []);
});

test("adresa na místě kurzoru", () => {
  const text = "Viz https://example.org/a. Konec [m](https://example.org/m)";
  assert.equal(linkAt(text, 2), undefined);
  assert.equal(linkAt(text, 10), "https://example.org/a");
  assert.equal(linkAt(text, 27), undefined);
  assert.equal(linkAt(text, text.length - 3), "https://example.org/m");
});
