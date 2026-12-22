// Druh svazku podle zapsané svatby. Spuštění: node --test "src/**/*.test.mjs"
import { test } from "node:test";
import assert from "node:assert/strict";
import { hasWedding, unionKind } from "./unionKind.ts";

const event = (kind, date = "", place = "") => ({ id: null, kind, date, place, description: "", details: [] });

test("partneři se zapsanou svatbou jsou manželé, po vymazání zase partneři", () => {
  assert.equal(unionKind("partners", false, [event("marriage")]), "partners");
  assert.equal(unionKind("partners", false, [event("marriage", "1890")]), "married");
  assert.equal(unionKind("partners", false, [event("marriage", "", "Opava")]), "married");
  assert.equal(unionKind("partners", false, [event("marriage", " ")]), "partners");
  assert.equal(unionKind("partners", false, [event("divorce", "1900")]), "partners");
  assert.equal(unionKind("partners", false, [event("marriage", "1890"), event("divorce", "1900")]), "divorced");
});

test("dříve uložený druh svazku se nemění", () => {
  const wedding = [event("marriage", "1890")];
  assert.equal(hasWedding(wedding), true);
  assert.equal(unionKind("partners", true, wedding), "partners");
  assert.equal(unionKind("divorced", false, wedding), "divorced");
  assert.equal(unionKind("married", false, [event("marriage")]), "married");
});
