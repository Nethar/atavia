// Skrytí seznamu osob do proužku a jeho rozbalení (tlačítko, proužek, Ctrl+B, Ctrl+F). Syntetická data.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, Key, menu, modal, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const LIST = By.css("ul.people");
const STRIP = By.css("[data-list-strip]");
const TOGGLE = By.css("[data-list-toggle]");
const ctrl = (key) => driver.actions().keyDown(Key.CONTROL).sendKeys(key).keyUp(Key.CONTROL).perform();
const js = (code) => driver.executeScript(code);
const left = () => js("return Math.round(document.querySelector('.main > .right').getBoundingClientRect().left)");
const toggleAt = () => js("const r = document.querySelector('[data-list-toggle]').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]");

test("seznam osob jde skrýt do proužku a znovu rozbalit", async () => {
  await familyTree();
  await el(LIST);
  const wide = await left();
  const before = await toggleAt();

  await click(TOGGLE);
  await gone(LIST);
  await el(STRIP);
  assert.ok((await left()) < 60 && wide > 200, `${wide} → ${await left()}`);
  // tlačítko zůstane na svém místě, takže ho druhé kliknutí zase rozbalí
  const after = await toggleAt();
  assert.ok(Math.abs(after[0] - before[0]) <= 4 && Math.abs(after[1] - before[1]) <= 4, `${before} → ${after}`);
  assert.equal(await js("return JSON.parse(localStorage.getItem('layout')).listHidden"), true);
  await click(TOGGLE);
  await el(LIST);
  assert.equal(await left(), wide);

  // Ctrl+B skryje, kliknutí do proužku rozbalí a vybraná osoba je v seznamu vidět
  await ctrl("b");
  await gone(LIST);
  await click(By.css("[data-list-strip] .label"));
  await el(By.css("ul.people button.active"));

  // Ctrl+F na kartě skrytý seznam rozbalí a skočí do hledání
  await click(byText("Karta osoby", "button"));
  await ctrl("b");
  await gone(LIST);
  await ctrl("f");
  const search = await el(By.css("input.search"));
  assert.equal(await driver.executeScript("return document.activeElement === arguments[0]", search), true);
});

test("přehled vlevo se otevře i při skrytém seznamu a po zavření se vrátí proužek", async () => {
  await ctrl("b");
  await el(STRIP);
  await menu("Úpravy", "Hledat…");
  await el(By.css(".main > aside [data-panel]"));
  await gone(STRIP);
  // otevřený přehled zkratka nezavře
  await ctrl("b");
  await el(By.css(".main > aside [data-panel]"));
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await el(STRIP);

  // + Osoba zůstane po ruce i bez seznamu
  await click(By.css("[data-list-strip] .add"));
  await modal();

  // nastavení zůstává i pro další soubory testů (běží po sobě v témže profilu), seznam musí být zase vidět
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
  await click(TOGGLE);
  await el(LIST);
  assert.equal(await js("return JSON.parse(localStorage.getItem('layout')).listHidden"), false);
});
