import { test } from "node:test";
import assert from "node:assert/strict";
import { uniqueKeys } from "./uniqueKeys.ts";

const pass = (key, list) => list.map((v, i) => key(v, i));

test("různé položky si klíč nechají", () => {
  let repeats = 0;
  const key = uniqueKeys((v) => v.id, () => repeats++);
  assert.deepEqual(pass(key, [{ id: 1 }, { id: 2 }]), [1, 2]);
  assert.deepEqual(pass(key, [{ id: 2 }, { id: 1 }]), [2, 1]);
  assert.equal(repeats, 0);
});

test("opakovaná položka má vlastní, stálý klíč a ohlásí se jednou", () => {
  let repeats = 0;
  const key = uniqueKeys((v) => v, () => repeats++);
  const first = pass(key, ["a", "b", "a", "a"]);
  assert.equal(new Set(first).size, 4);
  assert.deepEqual(first.slice(0, 2), ["a", "b"]);
  const second = pass(key, ["a", "b", "a", "a"]);
  second.forEach((k, i) => assert.equal(k, first[i]));
  assert.equal(repeats, 1);
});

test("dvojí dotaz na tentýž řádek dá stejný klíč", () => {
  const key = uniqueKeys((v) => v, () => {});
  const keys = ["a", "a", "b"].map((v, i) => [key(v, i), key(v, i)]);
  for (const [x, y] of keys) assert.equal(x, y);
  assert.equal(new Set(keys.map((k) => k[0])).size, 3);
});
