import assert from "node:assert/strict";
import { test } from "node:test";
import { outcome } from "./plan.ts";

const has = (...values) => ({ person: 1, values, locked: false });

test("náhled hromadného vyplnění", () => {
  assert.equal(outcome("birth_place", "Telč", false, false, undefined), "fill");
  assert.equal(outcome("birth_place", "Telč", false, false, has("Brno")), "replace");
  assert.equal(outcome("birth_place", "Telč", true, false, has("Brno")), "keep");
  assert.equal(outcome("birth_place", " Telč ", false, false, has("Telč")), "same");
  assert.equal(outcome("occupation", "kovář", false, false, has("mlynář")), "append");
  assert.equal(outcome("occupation", "kovář", false, false, has("mlynář", "kovář")), "same");
  assert.equal(outcome("death_place", "Telč", false, true, undefined), "living");
  assert.equal(outcome("birth_place", "Telč", false, true, undefined), "fill");
  assert.equal(outcome("birth_place", "Telč", false, false, { person: 1, values: [], locked: true }), "locked");
});
