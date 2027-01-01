import assert from "node:assert/strict";
import { test } from "node:test";
import { pickLanguage } from "./system.ts";

const KNOWN = ["cs", "sk", "en", "de", "pl", "fr", "pt"];

test("první jazyk počítače, který program umí, jinak angličtina", () => {
  assert.equal(pickLanguage(["cs-CZ", "en-US"], KNOWN), "cs");
  assert.equal(pickLanguage(["de-AT"], KNOWN), "de");
  assert.equal(pickLanguage(["hu-HU", "sk", "en"], KNOWN), "sk");
  assert.equal(pickLanguage(["pt_BR.UTF-8"], KNOWN), "pt");
  assert.equal(pickLanguage(["es-ES", "it"], KNOWN), "en");
  // kašubština (csb) není čeština
  assert.equal(pickLanguage(["csb-PL", "pl-PL"], KNOWN), "pl");
  assert.equal(pickLanguage([], KNOWN), "en");
});
