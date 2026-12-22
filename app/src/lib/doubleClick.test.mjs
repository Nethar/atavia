// Rozpoznání druhého kliku dvojkliku podle doby a místa (spouští CI: node --test "app/src/**/*.test.mjs").
import { test } from "node:test";
import assert from "node:assert/strict";
import { DOUBLE_MS, DOUBLE_PX, isSecondClick } from "./doubleClick.ts";

const at = (clientX, clientY, timeStamp, detail = 1) => ({ clientX, clientY, timeStamp, detail });
const first = at(100, 100, 1000);

test("rychlý klik na stejném místě je druhý, i když ho systém počítá znovu od jedné", () => {
  assert.equal(isSecondClick(first, at(100, 100, 1200)), true);
  assert.equal(isSecondClick(first, at(100 + DOUBLE_PX, 100, 1000 + DOUBLE_MS)), true);
});

test("pomalý klik a klik jinam jsou nové kliky", () => {
  assert.equal(isSecondClick(first, at(100, 100, 1001 + DOUBLE_MS)), false);
  assert.equal(isSecondClick(first, at(101 + DOUBLE_PX, 100, 1100)), false);
  assert.equal(isSecondClick(first, at(300, 100, 1100, 2)), false);
});

test("delší doba dvojkliku nastavená v systému platí", () => {
  assert.equal(isSecondClick(first, at(100, 100, 1800, 2)), true);
});

test("klávesnice (pořadí kliku 0) dvojklik nedělá", () => {
  assert.equal(isSecondClick(at(0, 0, 1000, 0), at(0, 0, 1100, 0)), false);
});
