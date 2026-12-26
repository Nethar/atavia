import assert from "node:assert/strict";
import { test } from "node:test";
import { savedBytes, staysAt } from "./images.ts";

const use = (record) => ({ person: 1, name: "Jan", what: "Svatba", book: "Kniha", page: "1", record });
const change = (key, action, media, record, elsewhere, rest = {}) => ({
  key, action, media, title: "", size: 100, linked: false, uses: [use(record)], elsewhere, new_media: null, new_size: 0, frames_lost: 0, ...rest,
});

test("obrázek se smaže, až když ho odebere každý zápis", () => {
  const a = change("a", "remove", 1, 10, [use(20)]);
  const b = change("b", "remove", 1, 20, [use(10)]);
  const all = [a, b];
  assert.equal(staysAt(a, all, { a: true }).length, 1);
  assert.equal(savedBytes(all, { a: true, b: false }), 0);
  assert.equal(staysAt(a, all, { a: true, b: true }).length, 0);
  assert.equal(savedBytes(all, { a: true, b: true }), 100, "tentýž obrázek se počítá jednou");
});

test("fotka osoby zůstane vždy", () => {
  const a = change("a", "remove", 1, 10, [use(null)]);
  assert.equal(staysAt(a, [a], { a: true }).length, 1);
  assert.equal(savedBytes([a], { a: true }), 0);
});

test("výměna ušetří rozdíl, odkaz na disk nic", () => {
  const smaller = change("x", "replace", 1, 10, [], { new_media: 5, new_size: 30 });
  const larger = change("y", "replace", 2, 10, [], { new_media: 6, new_size: 500 });
  const link = change("z", "remove", 3, 10, [], { linked: true, size: 0 });
  assert.equal(savedBytes([smaller, larger, link], { x: true, z: true }), 70);
  assert.equal(savedBytes([smaller, larger, link], { y: true }), 0);
});
