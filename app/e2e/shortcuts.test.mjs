// Zkratky v popiscích podle platformy: ve Windows a Linuxu Ctrl/Alt, na Macu ⌘/⌥ (lib/keys.ts).
// Testy běží na Linuxu a Windows, takže tu musí být slova, nikdy zástupné {{…}}.
import { test } from "node:test";
import { assert, By, driver, el, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

test("popisky tlačítek ukazují zkratky pro tuto platformu", async () => {
  await newTreeWithPerson();
  const undo = await el(By.css('button[title^="Zpět:"]'));
  assert.match(await undo.getAttribute("title"), /\(Ctrl\+Z\)$/);
  const back = await el(By.css('header button[title^="Zpět ("]'));
  assert.equal(await back.getAttribute("title"), "Zpět (Alt+←)");
  const find = await el(By.css("header button.find"));
  assert.match(await find.getAttribute("title"), /\(Ctrl\+K\)$/);
  const leftovers = await driver.executeScript(
    "return [...document.querySelectorAll('[title],[aria-label]')].map((e) => (e.getAttribute('title') || '') + (e.getAttribute('aria-label') || '')).filter((s) => s.includes('{{'));",
  );
  assert.deepEqual(leftovers, [], "zůstal nenahrazený zástupný text zkratky");
});
