// Letopočet z textu data: i před rokem 1000 a u přibližných dat.
import { test } from "node:test";
import assert from "node:assert/strict";
import { yearOf } from "./util.ts";

test("rok se třemi i čtyřmi číslicemi", () => {
  assert.equal(yearOf("12.3.1890"), "1890");
  assert.equal(yearOf("2.4.748"), "748");
  assert.equal(yearOf("okolo 950"), "950");
  assert.equal(yearOf("mezi 948 a 1002"), "948");
});

test("bez roku je výsledek prázdný", () => {
  for (const date of ["", "12.3.", "za Rakouska", null, undefined]) assert.equal(yearOf(date), "");
});
