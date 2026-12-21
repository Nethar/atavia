// Místo i pro neznámé předky: strom Předci a vějíř nakreslí prázdná místa až do zvolené
// generace (pravidelný vývod na vpisování rukou). Data jsou syntetická.
import { after, test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, modal, newTreeWithPerson, treeLook, ancestorsTree, useApp } from "./helpers.mjs";

after(async () => {
  await driver?.executeScript("localStorage.removeItem('treeLook'); localStorage.removeItem('fanLook')").catch(() => {});
});

useApp();

const count = async (css) => (await driver.findElements(By.css(css))).length;

test("strom Předci: prázdná místa pro neznámé předky až do zvolené generace", async () => {
  // volba se pamatuje; začíná se z výchozího stavu (vypnuto)
  await driver.executeScript("localStorage.removeItem('treeLook'); localStorage.removeItem('fanLook')");
  await newTreeWithPerson();
  await click(byText("+ Přidat otce", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Josef");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await click(byText("Strom", "button"));
  await ancestorsTree();
  // tři generace nad osobou
  await driver.executeScript(
    "const i = document.querySelector('.toolbar .gens input'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, '3'); i.dispatchEvent(new Event('input', { bubbles: true }));",
  );
  await driver.wait(async () => (await count("svg g.node")) === 2, 10000);
  // výchozí stav: bez prázdných míst
  assert.equal(await count("svg g.blank"), 0);
  await treeLook();
  await click(By.css("[data-option=blanks]"));
  // 2 + 4 + 8 míst nad osobou, známý je jen otec
  await driver.wait(async () => (await count("svg g.blank")) === 13, 10000);
  assert.equal(await count("svg g.node"), 2);
  // vypnutím prázdná místa zmizí
  await click(By.css("[data-option=blanks]"));
  await driver.wait(async () => (await count("svg g.blank")) === 0, 10000);
  await click(By.css("[data-option=blanks]"));
  await driver.wait(async () => (await count("svg g.blank")) === 13, 10000);
});

test("vějíř: prázdné výseče pro neznámé předky", async () => {
  await click(byText("Vějíř", "button"));
  // bez volby jen osoba a otec
  await driver.wait(async () => (await count("svg g.segment")) === 2, 10000);
  await treeLook();
  await click(By.css("[data-option=blanks]"));
  // 5 generací: 1 + 2 + 4 + 8 + 16 + 32 výsečí
  await driver.wait(async () => (await count("svg g.segment")) === 63, 10000);
  await click(By.css("[data-option=blanks]"));
  await driver.wait(async () => (await count("svg g.segment")) === 2, 10000);
});
