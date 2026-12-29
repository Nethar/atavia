// Skrytí seznamu osob a jeho návrat (tlačítko Seznam v levém pruhu, Ctrl+B, Ctrl+F). Syntetická data.
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, Key, menu, modal, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const LIST = By.css("ul.people");
const HIDDEN = By.css("[data-side-bar][data-list=hidden]");
const TOGGLE = By.css("[data-list-toggle]");
const ctrl = (key) => driver.actions().keyDown(Key.CONTROL).sendKeys(key).keyUp(Key.CONTROL).perform();
const js = (code) => driver.executeScript(code);
const left = () => js("return Math.round(document.querySelector('.main > .right').getBoundingClientRect().left)");
const toggleAt = () => js("const r = document.querySelector('[data-list-toggle]').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]");

test("seznam osob jde skrýt a znovu ukázat", async () => {
  await familyTree();
  await el(LIST);
  const wide = await left();
  const before = await toggleAt();

  await click(TOGGLE);
  await gone(LIST);
  await el(HIDDEN);
  assert.ok((await left()) < 80 && wide > 200, `${wide} → ${await left()}`);
  // tlačítko zůstane na svém místě, takže ho druhé kliknutí zase rozbalí
  const after = await toggleAt();
  assert.ok(Math.abs(after[0] - before[0]) <= 4 && Math.abs(after[1] - before[1]) <= 4, `${before} → ${after}`);
  assert.equal(await js("return JSON.parse(localStorage.getItem('layout')).listHidden"), true);
  await click(TOGGLE);
  await el(LIST);
  assert.equal(await left(), wide);

  // Ctrl+B skryje, tlačítko ukáže a vybraná osoba je v seznamu vidět
  await ctrl("b");
  await gone(LIST);
  await click(TOGGLE);
  await el(By.css("ul.people button.active"));

  // Ctrl+F na kartě skrytý seznam rozbalí a skočí do hledání
  await click(By.css("[data-view=card]"));
  await ctrl("b");
  await gone(LIST);
  await ctrl("f");
  const search = await el(By.css("input.search"));
  assert.equal(await driver.executeScript("return document.activeElement === arguments[0]", search), true);
});

test("přehled vlevo se otevře i při skrytém seznamu a po zavření zůstane skrytý", async () => {
  await ctrl("b");
  await el(HIDDEN);
  await menu("Úpravy", "Podrobné hledání…");
  await el(By.css(".main > aside [data-panel]"));
  await el(HIDDEN);
  // otevřený přehled zkratka nezavře
  await ctrl("b");
  await el(By.css(".main > aside [data-panel]"));
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await el(HIDDEN);

  // tlačítko Seznam otevřený přehled vymění za seznam osob
  await menu("Úpravy", "Podrobné hledání…");
  await el(By.css(".main > aside [data-panel]"));
  await click(TOGGLE);
  await gone(By.css(".main > aside [data-panel]"));
  await el(LIST);
  await click(TOGGLE);
  await gone(LIST);

  // + Osoba zůstane po ruce i bez seznamu
  await click(By.css("[data-side-bar] [data-add-person]"));
  await modal();

  // nastavení zůstává i pro další soubory testů (běží po sobě v témže profilu), seznam musí být zase vidět
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
  await click(TOGGLE);
  await el(LIST);
  assert.equal(await js("return JSON.parse(localStorage.getItem('layout')).listHidden"), false);
});

test("dlouhý posunutý seznam není po rozbalení prázdný, i když v něm vybraná osoba není", async () => {
  // 500 osob: seznam vykresluje jen viditelné řádky
  const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-"));
  const ged = path.join(dir, "dlouhy.ged");
  const people = Array.from({ length: 500 }, (_, i) => `0 @I${i + 1}@ INDI\n1 NAME ${i ? `Osoba${i}` : "Vybraný"} /${i ? "Zkušební" : "Jiný"}/\n1 SEX M\n`);
  writeFileSync(ged, `0 HEAD\n1 SOUR TEST\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n${people.join("")}0 TRLR\n`);
  const saved = path.join(dir, "Dlouhý.atavia");
  await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('gedcom_import', { path: arguments[0], options: {}, saveTo: arguments[1] }).then(() => done(), (e) => done(e));",
    ged,
    saved,
  );
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Dlouhý' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("500 z 500 osob"), 20000);
  await js("localStorage.removeItem('recentFiles'); localStorage.removeItem('openLastOnStart')");
  await click(By.css("ul.people button[data-name*='Vybraný']"));
  await (await el(By.css("input.search"))).sendKeys("Zkušební");
  await el(containing("499 z 500 osob"));
  await js("document.querySelector('ul.people').scrollTop = 5000");
  await driver.sleep(300);
  await click(TOGGLE);
  await gone(LIST);
  await click(TOGGLE);
  await el(LIST);
  const visible = () =>
    js("const u = document.querySelector('ul.people').getBoundingClientRect(); return [...document.querySelectorAll('ul.people button')].filter((b) => { const r = b.getBoundingClientRect(); return r.bottom > u.top && r.top < u.bottom; }).length");
  await driver.wait(async () => (await visible()) > 5, 5000, "v rozbaleném seznamu nejsou vidět osoby");
});
