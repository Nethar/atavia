// Testy ženských podob příjmení (spouští CI: node --test "app/src/**/*.test.mjs").
import { test } from "node:test";
import assert from "node:assert/strict";
import { femaleSurname, knownFemaleSurname, familyOf, maleSurname, usePolishWhen, useSurnamesOf } from "./forms.ts";

test("ženské podoby podle pravidel", () => {
  for (const [man, woman] of [
    ["Novák", "Nováková"], ["Novotný", "Novotná"], ["Krejčí", "Krejčí"], ["Kurek", "Kurková"], ["Bek", "Beková"],
    ["Svoboda", "Svobodová"], ["NOVÁK", "NOVÁKOVÁ"], ["", ""],
    ["Čierny", "Čierna"], ["Biely", "Biela"], ["Krásny", "Krásna"], ["Slánsky", "Slánska"], ["Múdry", "Múdra"], ["Krátky", "Krátka"],
    ["Nagy", "Nagyová"], ["Király", "Királyová"], ["Csáky", "Csákyová"], ["Pálffy", "Pálffyová"], ["Kéry", "Kéryová"],
    ["Vrabec", "Vrabcová"], ["Němec", "Němcová"], ["Moravec", "Moravcová"], ["Kadlec", "Kadlecová"], ["Švec", "Švecová"],
    ["Havel", "Havlová"], ["Kysel", "Kyselová"], ["Krajčo", "Krajčová"], ["Horváth", "Horváthová"],
  ]) assert.equal(femaleSurname(man), woman, man);
});

test("z ženského tvaru se mužský neodvozuje", () => {
  assert.equal(maleSurname("Nováková"), "");
  assert.equal(maleSurname("Čierna"), "");
  assert.equal(maleSurname("Svoboda"), "Svoboda");
  assert.equal(maleSurname("Skála"), "Skála");
});

test("přednost má tvar, který už v rodokmenu je", () => {
  const p = (surname, sex, birth_surname = "") => ({ surname, birth_surname, sex });
  const list = [p("Hudec", "Male"), p("Hudecová", "Female"), p("Kowalski", "Male"), p("Nováková", "Female", "Kowalska"), p("Bílá", "Female")];
  useSurnamesOf(() => list);
  assert.equal(knownFemaleSurname("Hudec"), "Hudecová");
  assert.equal(knownFemaleSurname("Kowalski"), "Kowalska");
  assert.equal(knownFemaleSurname("Vrabec"), "Vrabcová");
});

test("polská příjmení", () => {
  for (const [man, woman] of [
    ["Kowalski", "Kowalska"], ["Potocki", "Potocka"], ["Zawadzki", "Zawadzka"], ["WIŚNIEWSKI", "WIŚNIEWSKA"],
    ["Zięba", "Zięba"], ["Wałęsa", "Wałęsa"], ["Nowak", "Nowaková"],
  ]) assert.equal(femaleSurname(man), woman, man);
  usePolishWhen(() => true);
  for (const [man, woman] of [["Nowak", "Nowak"], ["Wójcik", "Wójcik"], ["Kowalczyk", "Kowalczyk"], ["Kowalski", "Kowalska"], ["Dudek", "Dudek"], ["Novák", "Nováková"]])
    assert.equal(femaleSurname(man), woman, man);
  usePolishWhen(() => false);
  for (const s of ["Kowalska", "Wolska", "Górska", "Potocka", "Zawadzka", "Nowakówna"]) assert.equal(maleSurname(s), "", s);
  for (const s of ["Laska", "Placka", "Sowa", "Nowak", "Zięba"]) assert.equal(maleSurname(s), s, s);
});

test("polské ženské tvary patří k rodině", () => {
  const men = new Set(["nowak", "kowalski", "zaremba", "laska"]);
  assert.equal(familyOf("Nowakowa", men), "nowak");
  assert.equal(familyOf("Nowakówna", men), "nowak");
  assert.equal(familyOf("Zarembówna", men), "zaremba");
  assert.equal(familyOf("Kowalska", men), "kowalski");
  assert.equal(familyOf("Sowa", men), null);
});

test("příjmení, které ženy v rodokmenu mají beze změny, se nemění", () => {
  const p = (surname, sex) => ({ surname, birth_surname: "", sex });
  const list = [p("Nowak", "Male"), p("Nowak", "Female"), p("Kurek", "Male"), p("Kurek", "Female"), p("Kurková", "Female")];
  useSurnamesOf(() => list);
  assert.equal(knownFemaleSurname("Nowak"), "Nowak");
  assert.equal(knownFemaleSurname("Kurek"), "Kurková");
});
