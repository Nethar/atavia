// Letopočet z textu data: i před rokem 1000 a u přibližných dat.
import { test } from "node:test";
import assert from "node:assert/strict";
import { yearNumber, yearOf } from "./util.ts";

test("rok se třemi i čtyřmi číslicemi", () => {
  assert.equal(yearOf("12.3.1890"), "1890");
  assert.equal(yearOf("2.4.748"), "748");
  assert.equal(yearOf("okolo 950"), "950");
  assert.equal(yearOf("mezi 948 a 1002"), "948");
});

test("rok s nečitelnou číslicí", () => {
  assert.equal(yearOf("28.4.19xx"), "19xx");
  assert.equal(yearOf("okolo 18??"), "18??");
  assert.equal(yearOf("2x.4.1945"), "1945");
  assert.equal(yearOf("1890?"), "1890");
  assert.equal(yearOf("950?"), "950");
  assert.equal(yearNumber("28.4.19x5"), 1905);
  assert.equal(yearNumber("28.4.19x5", 9), 1995);
  assert.equal(yearNumber("12.3."), null);
});

test("bez roku je výsledek prázdný", () => {
  for (const date of ["", "12.3.", "za Rakouska", null, undefined]) assert.equal(yearOf(date), "");
});
