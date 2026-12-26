// Úpravy otevřené hned po uložení předchozích: nesmí vyjít ze starého stavu karty a přepsat ho.
import { test } from "node:test";
import { assert, By, byText, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

test("druhá úprava hned po první o nic nepřijde", async () => {
  await newTreeWithPerson();
  await (await el(byText("Upravit", "button"))).click();
  await modal();
  const surname = await inModal(By.css('input[placeholder="Příjmení"]'));
  await surname.sendKeys("ský");
  // karta se po uložení načte se zpožděním, jako u velkého rodokmenu
  await driver.executeScript(`
    const original = window.fetch;
    window.__cards = 0;
    window.fetch = async (url, ...rest) => {
      if (String(url).includes("person_card") && window.__cards++ === 0) await new Promise((r) => setTimeout(r, 1500));
      return original(url, ...rest);
    };`);
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await (await el(byText("Upravit", "button"))).click();
  await modal();
  const again = await inModal(By.css('input[placeholder="Příjmení"]'));
  const value = await again.getAttribute("value");
  assert.ok((await driver.executeScript("return window.__cards")) >= 1, "načtení karty se nezpozdilo");
  assert.equal(value, "Testovacíský");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Jan Testovacíský", "h1"));
});
