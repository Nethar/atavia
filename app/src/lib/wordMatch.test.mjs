// Číslo se v hledání najde jen celé.
import { test } from "node:test";
import assert from "node:assert/strict";
import { hasWord } from "./wordMatch.ts";
import { highlight, matches, searchWords } from "./peopleList.ts";

test("číslo domu jen celé", () => {
  for (const text of ["sytova 2", "sytova cp. 2", "sytova 2/15", "2, sytova", "26 a 2"]) assert.ok(hasWord(text, "2"), text);
  for (const text of ["sytova 26", "sytova 52", "sytova 12", "sytova 200"]) assert.ok(!hasWord(text, "2"), text);
  assert.ok(hasWord("sytova 26", "syt"));
  assert.ok(hasWord("sytova 26", "sytova 26"));
  assert.ok(!hasWord("sytova 26", "sytova 2"));
  assert.ok(hasWord("osoba851", "osoba85"));
  assert.ok(!hasWord("cp.26", "cp.2"));
  assert.ok(hasWord("+420777123456", "777123456"));
});

test("data a letopočty", () => {
  assert.ok(hasWord("16.8.1898", "1898", true));
  assert.ok(hasWord("16.8.1898", "189", true));
  assert.ok(hasWord("16.8.1898", "16.8.", true));
  assert.ok(!hasWord("16.8.1898", "6.8.", true));
  assert.ok(!hasWord("16.8.1898", "898", true));
});

test("seznam osob", () => {
  const p = { id: 1, given: "Jan", surname: "Novák", birth_surname: "", birth: "2.5.1872", death: null, ident: "15" };
  const found = (query, place) => matches(p, searchWords(query), place);
  assert.ok(found("novak 1872", ""));
  assert.ok(found("novak 187", ""));
  assert.ok(found("novak 1", "") && found("novak 18", "") && !found("novak 5", ""));
  assert.ok(found("novak 15", ""));
  assert.ok(found("2", ""));
  assert.ok(found("sytova 2", "Sytová 2"));
  assert.ok(!found("sytova 2", "Sytová 26"));
  assert.ok(!found("sytova 18", "Sytová 26"));
  assert.ok(found("sytova 1872", "Sytová 26"));
  assert.deepEqual(highlight("Sytová 26, čp. 2", ["2"]).filter((x) => x.hit).length, 1);
});
