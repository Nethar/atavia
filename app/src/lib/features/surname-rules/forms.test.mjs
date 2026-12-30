// Testy ženských podob příjmení (spouští CI: node --test "app/src/**/*.test.mjs").
import { test } from "node:test";
import assert from "node:assert/strict";
import { femaleSurname, knownFemaleSurname, maleSurname, useSurnamesOf } from "./forms.ts";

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
