// Testy srozumitelného popisu chyb aktualizace (spouští CI: node --test "app/src/**/*.test.mjs").
import { test } from "node:test";
import assert from "node:assert/strict";
import { describeFailure, isNetworkError } from "./failure.ts";

test("chyby spojení se poznají", () => {
  assert.ok(isNetworkError("error sending request for url (https://atavia.nethar.cz/update/latest.json)"));
  assert.ok(isNetworkError("operation timed out"));
  assert.ok(isNetworkError("dns error: failed to lookup address information"));
  assert.ok(isNetworkError("tcp connect error: Connection refused (os error 10061)"));
  assert.ok(!isNetworkError("signature verification failed"));
  assert.ok(!isNetworkError("Access is denied. (os error 5)"));
});

test("selhaná kontrola: spojení, nebo jiná chyba; text zůstane v podrobnostech", () => {
  const f = describeFailure("check", "error sending request for url (x); error sending request for url (y)");
  assert.equal(f.kind, "connect");
  assert.match(f.detail, /error sending request/);
  assert.equal(describeFailure("check", "unexpected character in version").kind, "check");
});

test("stahování a instalace se rozliší", () => {
  assert.equal(describeFailure("install", new Error("error sending request for url (z)")).kind, "download");
  assert.equal(describeFailure("install", "signature verification failed").kind, "install");
  assert.equal(describeFailure("install", new Error("Access is denied.")).detail, "Access is denied.");
});
