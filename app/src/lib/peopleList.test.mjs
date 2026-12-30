// Skupiny seznamu osob podle příjmení: mužský a ženský tvar téže rodiny patří k sobě.
import assert from "node:assert/strict";
import { test } from "node:test";
import { familyKeys, withGroups } from "./peopleList.ts";

const surnameOf = (p) => p.surname;
let id = 0;
const person = (surname, sex, given = "X") => ({ id: ++id, surname, sex, given });

/** Nadpisy skupin s počtem osob, jak budou v seznamu. */
function groups(people, shown = people) {
  const keyOf = familyKeys(people, surnameOf);
  const sorted = [...shown].sort((a, b) => keyOf(a).localeCompare(keyOf(b), "cs"));
  return withGroups(sorted, surnameOf, keyOf).filter((r) => "group" in r).map((r) => `${r.group} ${r.count}`);
}

test("mužský a ženský tvar mají společnou skupinu, mužský je první", () => {
  assert.deepEqual(groups([person("Šimková", "Female"), person("Šimek", "Male"), person("Šimková", "Female")]), ["Šimek, Šimková 3"]);
  assert.deepEqual(groups([person("Novotná", "Female"), person("Novotný", "Male")]), ["Novotný, Novotná 2"]);
  assert.deepEqual(groups([person("Svobodová", "Female"), person("Svoboda", "Male")]), ["Svoboda, Svobodová 2"]);
  assert.deepEqual(groups([person("Kowalska", "Female"), person("Kowalski", "Male")]), ["Kowalski, Kowalska 2"]);
});

test("velikost písmen nerozhoduje", () => {
  assert.deepEqual(groups([person("KLUIBER", "Male"), person("Kluiber", "Male"), person("Kluiberová", "Female")]), ["KLUIBER, Kluiberová 3"]);
});

test("ženské příjmení bez muže v rodokmenu zůstane samo", () => {
  assert.deepEqual(groups([person("Kubátová", "Female"), person("Šimek", "Male")]), ["Kubátová 1", "Šimek 1"]);
});

test("když není jasné, ke které rodině patří, zůstane samo", () => {
  assert.deepEqual(groups([person("Kurek", "Male"), person("Kurk", "Male"), person("Kurková", "Female")]), ["Kurek 1", "Kurk 1", "Kurková 1"]);
});

test("různé rodiny se podobným příjmením nespojí", () => {
  assert.deepEqual(groups([person("Murry", "Male"), person("Murra", "Female")]), ["Murra 1", "Murry 1"]);
});

test("nadpis jmenuje jen tvary, které jsou v seznamu vidět", () => {
  const women = [person("Šimková", "Female")];
  assert.deepEqual(groups([...women, person("Šimek", "Male")], women), ["Šimková 1"]);
});

test("osoby bez příjmení jsou jedna skupina", () => {
  assert.deepEqual(groups([person("", "Female"), person("", "Male")]), [" 2"]);
});
