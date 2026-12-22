import { test } from "node:test";
import assert from "node:assert/strict";
import { check, optOut } from "./help-check.mjs";

test("změna rozhraní bez nápovědy neprojde", () => {
  assert.ok(check(["app/src/lib/TreeView.svelte"], ""));
});

test("změna rozhraní s nápovědou projde", () => {
  assert.equal(check(["app/src/lib/TreeView.svelte", "napoveda/stromy.html"], ""), null);
  assert.equal(check(["app/src/lib/TreeView.svelte", "site/img/napoveda/strom.webp"], ""), null);
});

test("výslovné „beze změny“ s důvodem projde, bez důvodu ne", () => {
  assert.equal(check(["app/src/routes/+page.svelte"], "Popis\n\nNápověda: beze změny, jen refaktoring\n"), null);
  assert.ok(check(["app/src/routes/+page.svelte"], "Nápověda: beze změny"));
  assert.equal(optOut("- nápověda: beze změny – oprava překlepu v kódu"), "oprava překlepu v kódu");
});

test("bez změny rozhraní se nápověda nekontroluje", () => {
  assert.equal(check(["crates/atavia-core/src/lib.rs", ".github/workflows/ci.yml", "app/e2e/x.test.mjs"], ""), null);
  assert.equal(check(["app/src/lib/peopleList.test.ts"], ""), null);
  assert.equal(check(["app/src/lib/features/help/texts.ts"], ""), null);
});
