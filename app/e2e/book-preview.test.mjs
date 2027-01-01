// Náhled stránek v okně Kniha rodu a Životopis.
import assert from "node:assert/strict";
import { test } from "node:test";
import { By, byText, click, containing, driver, el, gone, inModal, menu, modal, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const ready = () => el(By.css("[data-book-pages='ready'] img"));
const sources = () => driver.executeScript("return [...document.querySelectorAll('[data-book-pages] img')].map((i) => i.src)");
const check = async (text) => (await inModal(By.xpath(`.//label[normalize-space(.)='${text}']/input`))).click();
/** Náhled se překreslil: první stránka má jiný obrázek a je načtená. */
const redrawn = async (before) => {
  await driver.wait(async () => (await sources())[0] !== before[0], 10000, "překreslený náhled");
  await ready();
  await driver.wait(() => driver.executeScript("return [...document.querySelectorAll('[data-book-pages] img')].every((i) => i.naturalWidth > 300)"), 5000);
  return sources();
};

test("kniha rodu a životopis ukazují stránky PDF", async () => {
  await familyTree();
  await driver.executeScript("localStorage.removeItem('biography')");
  await click(containing("Testovací Jan", "button"));
  await el(containing("Jan Testovací", "h1"));
  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  await ready();
  let pages = await sources();
  assert.equal(pages.length, 1);

  // předci jsou dvě generace, každá na nové stránce; bez nového listu se vejdou na jeden
  await check("Předci");
  pages = await redrawn(pages);
  assert.equal(pages.length, 2);
  await check("Každá generace na novou stránku");
  pages = await redrawn(pages);
  assert.equal(pages.length, 1);
  await check("Všichni abecedně");
  pages = await redrawn(pages);
  assert.equal(pages.length, 1);
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // v životopisu se na stránky přepíná
  await click(byText("Životopis", "button"));
  await modal();
  assert.equal((await driver.findElements(By.css("[data-book-pages]"))).length, 0);
  await check("Stránky PDF");
  await ready();
  assert.equal((await sources()).length, 1);
  await check("Text");
  await gone(By.css("[data-book-pages]"));
  await el(byText("Kopírovat text", "button"));
  await driver.executeScript("localStorage.removeItem('biography')");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
