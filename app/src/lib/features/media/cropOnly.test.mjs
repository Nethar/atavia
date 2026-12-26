import assert from "node:assert/strict";
import { test } from "node:test";
import { freed, orderOf, staysAt } from "./cropOnly.ts";

const use = (record) => ({ person: 1, name: `z${record}`, what: "", book: "", page: "", record });
const image = (media, role, elsewhere = [], extra = {}) => ({ media, title: "", size: 100, linked: false, role, frame: null, shown: true, elsewhere, ...extra });
const record = (n, way, images) => ({ record: n, way, uses: [use(n)], images });

test("strana použitá u dvou zápisů se smaže, až když zmizí od obou", () => {
  const a = record(1, "keep", [image(9, "page", [use(2)]), image(5, "crop")]);
  const b = record(2, "keep", [image(9, "page", [use(1)]), image(6, "crop")]);
  const [first, second] = [orderOf(a, {}), orderOf(b, {})];
  assert.deepEqual(first, { record: 1, remove: [9], cut: [] });
  assert.equal(staysAt(a.images[0], [first]).length, 1);
  assert.equal(freed([a, b], [first]), 0);
  assert.equal(staysAt(a.images[0], [first, second]).length, 0);
  assert.equal(freed([a, b], [first, second]), 100);
  // fotka osoby zůstane vždy
  const photo = record(3, "cut", [image(7, "page", [use(null)])]);
  assert.deepEqual(orderOf(photo, {}), { record: 3, remove: [], cut: [7] });
  assert.equal(freed([photo], [orderOf(photo, {})]), 0);
});

test("nejistý zápis čeká na výběr a PDF nechá být", () => {
  const r = record(1, "unsure", [image(1, "unknown"), image(2, "unknown"), image(3, "unknown", [], { shown: false })]);
  assert.equal(orderOf(r, {}), null);
  assert.equal(orderOf(r, { 1: [1, 2] }), null);
  assert.deepEqual(orderOf(r, { 1: [2] }), { record: 1, remove: [1], cut: [] });
});
