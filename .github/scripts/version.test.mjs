// node --test .github/scripts/version.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { compare, newMinor, stampNews } from "./version.mjs";

test("nové x se po vydání nezvyšuje, jinak ano", () => {
  assert.equal(newMinor("2.1.0", "2.0.113"), true);
  assert.equal(newMinor("3.0.0", "2.9.9"), true);
  assert.equal(newMinor("2.0.114", "2.0.113"), false);
  assert.equal(newMinor("2.1.0", "2.1.0"), false);
  assert.equal(newMinor("2.1.5", "2.1.4"), false);
});

test("porovnání verzí", () => {
  assert.ok(compare("2.0.10", "2.0.9") > 0);
  assert.ok(compare("2.1.0", "2.0.113") > 0);
  assert.ok(compare("2.1.0-beta.1", "2.1.0") < 0);
});

test("velké novinky dostanou při vydání číslo verze, vydané zůstanou", () => {
  const source = `  { id: "b", version: "next", help: "x" },\n  { id: "a", version: "2.1.30", help: "y" },\n//   { id: "vzor", version: "next" }`;
  const stamped = stampNews(source, "2.1.31");
  assert.match(stamped, /id: "b", version: "2\.1\.31"/);
  assert.match(stamped, /id: "a", version: "2\.1\.30"/);
  assert.match(stamped, /vzor", version: "next"/);
});
