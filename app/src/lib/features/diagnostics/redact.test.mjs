// Popis chyby nesmí obsahovat údaje z rodokmenu; názvy z kódu a stopa v něm zůstat mají.
import { test } from "node:test";
import assert from "node:assert/strict";
import { privateWords, redact, stackFrames } from "./redact.ts";
import { buildReport } from "./report.ts";

const words = privateWords(["Jan", "Nováková Dvořáková", "Telč, okres Jihlava", null]);

test("chyba prohlížeče si nechá názvy z kódu", () => {
  for (const m of [
    "undefined is not an object (evaluating 'e.given')",
    "Cannot read properties of undefined (reading 'surname')",
    "Maximum call stack size exceeded",
  ]) assert.equal(redact(m, "TypeError", words), m);
});

test("adresa vysvětlení chyby Svelte zůstane celá", () => {
  assert.equal(redact("https://svelte.dev/e/each_key_duplicate", "Error", words), "https://svelte.dev/e/each_key_duplicate");
});

test("jména, místa, data a cesty zmizí", () => {
  const cases = [
    ['Unexpected token \'J\', "Jan Neznámý" is not valid JSON', "SyntaxError"],
    ["Keyed each block has duplicate key `Neznámý Jan` at indexes 1 and 3", "Error"],
    ["Osobu Jan Neznámý (12. 3. 1890, Telč) nelze smazat", ""],
    ["Soubor C:\\Users\\Neznámý\\Rod Nováků.atavia nejde otevřít: přístup odepřen (os error 5)", ""],
    ["unable to open /Users/neznámý/Naše rodina/strom.atavia", ""],
    ["nejde uložit „neznámý“", ""],
    ["Nováková is not defined", "ReferenceError"],
    ["narození 1890 je po smrti", ""],
    ["datum 2x.4.1890 nejde uložit", ""],
  ];
  for (const [m, name] of cases) {
    const out = redact(m, name, words);
    assert.doesNotMatch(out, /neznám|jan\b|novák|telč|1890|users|rodina|strom/i, out);
    assert.match(out, /…/);
  }
  assert.match(redact(cases[3][0], "", words), /os error 5/);
  assert.match(redact("failed (os error 1006)", "", words), /1006/);
});

test("stopa z Chrome i z WebKitu, bez zprávy chyby", () => {
  const chrome = "TypeError: Jan Novák\n    at https://zpráva\n    at PersonCardView (http://tauri.localhost/_app/immutable/chunks/Ab_1.js:12:345)\n    at Array.map (<anonymous>)\n    at http://tauri.localhost/_app/immutable/nodes/2.x.js:1:2";
  assert.deepEqual(stackFrames(chrome), ["PersonCardView (chunks/Ab_1.js:12:345)", "? (nodes/2.x.js:1:2)"]);
  const webkit = "PersonCardView@tauri://localhost/_app/immutable/chunks/Ab_1.js:12:345\nmap@[native code]\n@tauri://localhost/_app/immutable/nodes/2.x.js:1:2";
  assert.deepEqual(stackFrames(webkit), ["PersonCardView (chunks/Ab_1.js:12:345)", "? (nodes/2.x.js:1:2)"]);
});

test("celý popis", () => {
  const error = new TypeError("Cannot read properties of null (reading 'events')");
  error.stack = "x@tauri://localhost/_app/immutable/chunks/A.js:1:2";
  const text = buildReport(
    { kind: "render", part: "card", where: "karta osoby", error },
    {
      version: "2.1.28", system: { os: "Windows 11 (10.0.22631)", arch: "x86_64", webview: "143", package: "nsis" }, language: "cs",
      window: "1280×800", where: "záložka card", tree: "osob 5", started: Date.now() - 120_000,
      log: [{ at: Date.now(), text: "person_card", n: 2 }], pending: [{ command: "check_tree", since: Date.now() - 9000 }],
      earlier: [{ at: Date.now(), error: { code: "error", message: "Osoba Jan" } }], previous: null, words,
    },
  );
  for (const part of ["Atavia 2.1.28, Windows 11", "nevykreslilo se: karta osoby", "TypeError: Cannot read properties of null (reading 'events')", "x (chunks/A.js:1:2)", "person_card ×2", "check_tree 9 s", "z jádra [error]: Osoba …"])
    assert.ok(text.includes(part), `${part}\n${text}`);
  assert.doesNotMatch(text, /Jan/);
});
