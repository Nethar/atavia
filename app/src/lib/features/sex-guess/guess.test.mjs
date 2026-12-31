// Testy odhadu pohlaví podle jména (spouští CI: node --test "app/src/**/*.test.mjs").
import { test } from "node:test";
import assert from "node:assert/strict";
import { AMBIGUOUS, FEMALE, MALE, guessSex, listSex, nameKey, words } from "./guess.ts";

test("seznam jmen: česká, slovenská, stará a latinská", () => {
  for (const n of ["Vojtěch", "Vavřinec", "Joannes", "Wenceslaus", "Ján", "Jozef", "Franz", "Josephus"]) {
    assert.equal(guessSex(n, ""), "Male", n);
  }
  for (const n of ["Ludmila", "Marie", "Mária", "Catharina", "Agnes", "Theresia", "Anežka", "Alžbeta"]) {
    assert.equal(guessSex(n, ""), "Female", n);
  }
});

test("jména obou pohlaví zůstanou neznámá", () => {
  for (const n of ["Saša", "Nikola", "Alex", "Kim"]) assert.equal(guessSex(n, ""), null, n);
});

test("bez diakritiky, malými písmeny, více jmen", () => {
  assert.equal(guessSex("vojtech", ""), "Male");
  assert.equal(guessSex("Jan Nepomuk", ""), "Male");
  assert.equal(guessSex("Marie Anna", ""), "Female");
  assert.equal(guessSex("Jean-Pierre", ""), "Male");
  assert.equal(nameKey(" „Pepa“ "), "pepa");
});

test("neznámé jméno podle koncovky", () => {
  assert.equal(guessSex("Gotthardus", ""), "Male");
  assert.equal(guessSex("Kunigunda", ""), "Female");
  assert.equal(guessSex("Xyz", ""), null);
  // mužská jména na -a jsou v seznamu
  assert.equal(guessSex("Kuba", ""), "Male");
  assert.equal(guessSex("Honza", ""), "Male");
});

test("rodokmen má přednost před seznamem", () => {
  assert.equal(guessSex("Saša", "", { "saša": "Female" }), "Female");
  assert.equal(guessSex("Bohumil", "", { "bohumil": "Female" }), "Female");
  assert.equal(guessSex("Ctihodný", "", { "ctihodný": "Male" }), "Male");
});

test("příjmení", () => {
  assert.equal(guessSex("", "Nováková"), "Female");
  assert.equal(guessSex("Saša", "Malá"), "Female");
  assert.equal(guessSex("", "Novotný"), "Male");
  assert.equal(guessSex("", "Novakova"), "Female");
  assert.equal(guessSex("", "Kowalska"), "Female");
  assert.equal(guessSex("", "Kowalski"), "Male");
  assert.equal(guessSex("", "Novák"), null);
  assert.equal(guessSex("Saša", "Novák"), null);
  // jméno rozhodne dřív než koncovka příjmení
  assert.equal(guessSex("Marie", "Novotný"), "Female");
});

test("seznam: žádné jméno není u mužů i žen zároveň (taková patří mezi obojetná)", () => {
  const male = new Set(words(MALE).map((w) => w.toLowerCase()));
  const both = words(FEMALE).filter((w) => male.has(w.toLowerCase()));
  assert.deepEqual(both, []);
  for (const w of words(AMBIGUOUS)) assert.equal(listSex(w), "?", w);
});

test("polská jména", () => {
  for (const n of ["Tadeusz", "Antoni", "Michał", "Jacek", "Wincenty"]) assert.equal(guessSex(n, ""), "Male", n);
  for (const n of ["Katarzyna", "Jadwiga", "Beatrycze"]) assert.equal(guessSex(n, ""), "Female", n);
});

test("německá a rakouská jména", () => {
  for (const n of ["Balthasar", "Koloman", "Leonhard", "Veit", "Gottlieb", "Xaver"]) assert.equal(guessSex(n, ""), "Male", n);
  for (const n of ["Kreszenz", "Walburga", "Notburga", "Hildegund", "Theres", "Auguste"]) assert.equal(guessSex(n, ""), "Female", n);
});
