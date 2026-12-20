// Časová osa: vlastní událost „jen pro tento rodokmen“ se uloží do rodokmenu, jde vrátit
// (ne do paměti počítače). Data jsou syntetická.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, useApp } from "./helpers.mjs";
import { closeModal, familyTree, openTool } from "./search-data.mjs";

useApp();

const svgText = () => driver.executeScript("return document.querySelector('.scroll svg')?.textContent ?? ''");
const top = async (by) => {
  const dialogs = await driver.findElements(By.css("[aria-modal]"));
  return dialogs[dialogs.length - 1].findElement(by);
};
const treeEvents = () =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke('timeline_events').then(done, (e) => done('chyba: ' + e));",
  );

test("událost jen pro tento rodokmen", async () => {
  await driver.executeScript("localStorage.removeItem('timelineEvents'); localStorage.removeItem('timeline')");
  await familyTree();
  await openTool("Časová osa…");
  await el(By.css(".scroll svg"));
  await (await inModal(byText("Události…", "button"))).click();
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 2, 5000);
  await (await top(byText("+ Přidat událost", "button"))).click();
  await (await top(By.css('input[aria-label="Název"]'))).sendKeys("Požár obce");
  await (await top(By.css('input[aria-label="Od"]'))).sendKeys("1925");
  await (await top(By.css('input[aria-label="Do"]'))).click();
  await (await top(By.css('input[aria-label="jen pro tento rodokmen"]'))).click();
  await driver.wait(async () => (await treeEvents()).includes("Požár obce"), 5000, "událost není v rodokmenu");
  assert.equal(await driver.executeScript("return localStorage.getItem('timelineEvents') ?? ''").then((s) => s.includes("Požár obce")), false);
  await (await top(byText("Hotovo", "button"))).click();
  await driver.wait(async () => (await svgText()).includes("Požár obce"), 5000);
  await closeModal();
  await gone(By.css("[aria-modal]"));

  // krok jde vrátit
  await click(By.css('button[title^="Zpět:"]'));
  await driver.wait(async () => (await treeEvents()) === "", 5000, "Zpět událost nevrátilo");
  await click(By.css('button[title^="Znovu:"]'));
  await driver.wait(async () => (await treeEvents()).includes("Požár obce"), 5000);
});

