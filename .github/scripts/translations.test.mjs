import { test } from "node:test";
import assert from "node:assert/strict";
import { coreKeys, leaves } from "./translations.mjs";

test("klíče jádra i na víc řádků a bez tvarů množného čísla a pohlaví", () => {
  const src = `pub const TEXTS: &[(&str, &str)] = &[
    ("edit.a", "A"),
    (
        "edit.b",
        "B dlouhý text",
    ),
    ("people#one", "osoba"),
    ("people#few", "osoby"),
    ("born@f", "narozena"),
];`;
  assert.deepEqual([...coreKeys(src)].sort(), ["born", "edit.a", "edit.b", "people"]);
});

test("cesty k textům včetně funkcí", () => {
  assert.deepEqual(leaves({ a: "x", b: { c: "y", d: () => "z" } }), ["a", "b.c", "b.d"]);
});
