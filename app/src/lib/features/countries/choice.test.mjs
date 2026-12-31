// Testy výběru zemí (spouští CI: node --test "app/src/**/*.test.mjs").
import { test } from "node:test";
import assert from "node:assert/strict";
import { choiceFor, parseChoice } from "./choice.ts";

const list = (lang, saved, used) => choiceFor(lang, saved, used).countries.join(",");

test("nový uživatel dostane zemi podle jazyka", () => {
  assert.equal(list("cs", null, false), "CZ");
  assert.equal(list("sk", null, false), "SK");
  assert.equal(list("pl", null, false), "PL");
  assert.equal(list("de", null, false), "AT,DE");
  assert.equal(list("en", null, false), "CZ");
  // slovenčinu si přepne hned po prvním spuštění
  assert.equal(list("sk", choiceFor("cs", null, false), false), "SK");
});

test("kdo program už používá, tomu nic nezmizí", () => {
  assert.equal(list("cs", null, true), "CZ");
  assert.equal(list("sk", null, true), "CZ,SK");
  assert.equal(list("pl", null, true), "CZ,PL");
  assert.equal(list("de", null, true), "CZ,AT,DE");
  assert.equal(list("cs", { countries: ["SK"], auto: true }, true), "CZ,SK");
});

test("vlastní volba se s jazykem nemění", () => {
  const mine = parseChoice('{"countries":["CZ"],"auto":false}');
  assert.equal(list("sk", mine, false), "CZ");
  assert.equal(parseChoice("{"), null);
  assert.equal(parseChoice('{"countries":["XX","SK"]}').countries.join(), "SK");
});
