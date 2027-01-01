// Panel Řazení seznamu se zavře křížkem, klávesou Esc i kliknutím mimo něj. Syntetická data.
import { test } from "node:test";
import { assert, By, click, driver, el, Key, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const isOpen = () => driver.executeScript("return !!document.querySelector('.list-menu')");
const opened = async () => {
  await click(By.css("button.sort-button"));
  assert.equal(await isOpen(), true);
};
const closed = (how) => driver.wait(async () => !(await isOpen()), 3000, `panel zůstal otevřený: ${how}`);

test("panel řazení: křížek, Esc, klik mimo, volby ho nechají otevřený", async () => {
  await familyTree();
  await opened();
  // volba v panelu ho nezavře
  await click(By.css("input[data-compact]"));
  await click(By.css("input[data-compact]"));
  await click(By.css(".list-menu .sort-option:nth-of-type(2)"));
  assert.equal(await isOpen(), true);
  await click(By.css(".list-menu .close"));
  await closed("křížek");

  await opened();
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await closed("Esc");

  // klik na osobu panel zavře a osobu zároveň vybere, i když se pod ním seznam posune
  await opened();
  const person = await el(By.css("ul.people button[data-id]:not(.active)"));
  const id = await person.getAttribute("data-id");
  await person.click();
  await closed("klik na osobu");
  await driver.wait(
    () => driver.executeScript("return document.querySelector('ul.people button.active')?.dataset.id === arguments[0]", id),
    3000,
  );

  // totéž tlačítko panel zavře jako dřív
  await opened();
  await click(By.css("button.sort-button"));
  await closed("tlačítko");
});
