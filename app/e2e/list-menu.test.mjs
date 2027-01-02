// Panel Řazení seznamu se zavře křížkem, klávesou Esc i kliknutím mimo něj. Syntetická data.
import { test } from "node:test";
import { assert, By, click, driver, Key, useApp } from "./helpers.mjs";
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

  // klik mimo nabídku ji zavře; seznam se pod plovoucí nabídkou neposouvá
  const top = () => driver.executeScript("return Math.round(document.querySelector('ul.people').getBoundingClientRect().top)");
  const before = await top();
  await opened();
  assert.equal(await top(), before);
  await click(By.css(".list-tools .count"));
  await closed("klik mimo");

  // totéž tlačítko panel zavře jako dřív
  await opened();
  await click(By.css("button.sort-button"));
  await closed("tlačítko");
});
