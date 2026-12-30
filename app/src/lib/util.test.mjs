// Letopočet z textu data: i před rokem 1000 a u přibližných dat.
import { test } from "node:test";
import assert from "node:assert/strict";
import { shownYear, yearNumber, yearOf, yearSpan } from "./util.ts";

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

test("rok s jedinou hranicí", () => {
  const nb = "\u00a0";
  assert.equal(shownYear("po 1908"), `po${nb}1908`);
  assert.equal(shownYear("Před 3.5.1908"), `před${nb}1908`);
  assert.equal(shownYear("après 1908"), `après${nb}1908`);
  assert.equal(shownYear("depois de 1908"), `depois${nb}de${nb}1908`);
  assert.equal(shownYear("BEF 1908"), `bef${nb}1908`);
  assert.equal(shownYear("po 195x"), `po${nb}195x`);
  for (const date of ["1908", "okolo 1908", "3.5.1908", "mezi 1908 a 1910"]) assert.equal(shownYear(date), "1908");
  for (const date of ["po válce", "", null]) assert.equal(shownYear(date), "");
  assert.equal(yearSpan("1867", "1908"), "1867–1908");
  assert.equal(yearSpan("1867", shownYear("po 1908")), `1867 – po${nb}1908`);
});
