import { test } from "node:test";
import assert from "node:assert/strict";
import { coreKeys, leaves, localizedExports, missingCore, missingTexts } from "./translations.mjs";

test("klíče jádra i na víc řádků a s tvary množného čísla a pohlaví", () => {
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
  assert.deepEqual([...coreKeys(src)].sort(), ["born@f", "edit.a", "edit.b", "people#few", "people#one"]);
});

test("cesty k textům včetně funkcí", () => {
  assert.deepEqual(leaves({ a: "x", b: { c: "y", d: () => "z" } }), ["a", "b.c", "b.d"]);
});

test("chybějící překlady jádra: tvary podle pohlaví a množné číslo podle jazyka", () => {
  const cs = new Set(["a", "born@m", "born@f", "n#one", "n#few", "n#many", "wedding.1"]);
  assert.deepEqual(missingCore(cs, new Set(["a", "born", "n#one", "n#other"]), "en"), []);
  assert.deepEqual(missingCore(new Set(["b@m", "b@f", "b"]), new Set(["b@m", "b@f", "b@u"]), "fr"), []);
  assert.deepEqual(missingCore(cs, new Set(["born@m", "n#one"]), "en"), ["a", "born@f", "n#other"]);
  assert.deepEqual(missingCore(cs, new Set(["a", "born@m", "born@f", "n#one", "n#few"]), "pl"), ["n#many"]);
});

test("najde každý soubor s texty funkce, ať se konstanta jmenuje jakkoli", () => {
  assert.deepEqual(localizedExports("export const vx = localized({\n  cs: {} });\nexport const a = 1;"), ["vx"]);
});

test("chybějící texty rozhraní i s tečkou v klíči", () => {
  const cs = { a: "x", d: { "of.b": "křtil", c: "y" } };
  assert.deepEqual(missingTexts(cs, { a: "x", d: { "of.b": "krstil" } }), ["d.c"]);
  assert.deepEqual(missingTexts(cs, undefined), ["a", "d.of.b", "d.c"]);
});
