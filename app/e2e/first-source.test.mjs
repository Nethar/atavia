// První pramen v rodokmenu založený přímo na kartě osoby se připojí k události, i když se
// karta během vyplňování okna Nový pramen uloží a načte znovu. Syntetická data.
import { test } from "node:test";
import { assert, By, click, containing, driver, el, gone, inModal, Key, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
const button = (text) => By.xpath(`.//button[normalize-space(.)=${JSON.stringify(text)}]`);
const chosen = () =>
  driver.executeScript(
    "return [...document.querySelectorAll('.citation select')].map((s) => s.selectedOptions[0]?.text ?? '')",
  );

test("první pramen založený u narození na kartě se k narození připojí", async () => {
  await newTreeWithPerson();
  await click(By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='Narození']]`));
  // rozepsané datum se uloží po opuštění políčka, karta se tedy načte znovu při otevřeném okně
  const date = await el(By.xpath(`${editor}//input[contains(@class,'date')]`));
  await date.sendKeys("3.2.1900", Key.TAB);
  await click(By.xpath(`${editor}//button[normalize-space(.)='+ Pramen']`));
  const title = await inModal(By.css('input[placeholder^="např. Matrika"]'));
  await new Promise((r) => setTimeout(r, 1200));
  await title.sendKeys("Matrika N Třebíč 1890–1910");
  await (await inModal(button("Uložit"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => (await chosen()).some((t) => t.includes("Matrika N Třebíč 1890–1910")), 5000, "pramen u narození chybí");
  // strana se dopíše a po uložení karty všechno zůstane
  await (await el(By.css('input[placeholder^="Strana nebo folio"]'))).sendKeys("fol. 12");
  // klepnutí opustí políčko, karta se uloží a načte znovu; otevřený přepis nesmí zmizet
  await click(By.xpath(`${editor}//button[normalize-space(.)='+ Přepis']`));
  await new Promise((r) => setTimeout(r, 1200));
  assert.equal((await chosen()).length, 1);
  assert.equal((await driver.findElements(By.css(".transcript textarea"))).length, 1, "přepis zůstane otevřený");
  const page = await el(By.css('input[placeholder^="Strana nebo folio"]'));
  assert.equal(await page.getAttribute("value"), "fol. 12");
});
