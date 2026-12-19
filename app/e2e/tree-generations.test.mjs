// Počet generací ve stromu: pohled (přiblížení a poloha) zůstane, jak byl, přibudou jen osoby.
import { test } from "node:test";
import { By, byText, click, clickSvg, driver, el, gone, inModal, modal, newTreeWithPerson, useApp, assert } from "./helpers.mjs";

useApp();

const nodes = async () => (await driver.findElements(By.css("svg g.node"))).length;
/** Poloha a velikost boxu hlavní osoby (Jan) na obrazovce. */
async function rootRect() {
  const rect = await el(By.xpath("//*[name()='g'][contains(@class,'node')][contains(., 'Jan')]//*[name()='rect']"));
  return driver.executeScript("const r = arguments[0].getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round)", rect);
}

test("změna počtu generací nevrátí pohled na hlavní osobu", async () => {
  await newTreeWithPerson();
  await click(byText("Strom", "button"));
  await click(byText("Příbuzenstvo", "button"));
  await driver.wait(async () => (await nodes()) === 1, 10000);
  // otec, aby bylo co přidávat
  await clickSvg(await el(By.css("svg g[data-add='parent'] rect, svg g[data-add='parent'] circle")));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Josef");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => (await nodes()) === 2, 10000);

  // přiblížení, které by se návratem na osobu ztratilo
  const zoom = await el(By.css("button[aria-label='Zvětšit']"));
  await driver.executeScript("arguments[0].click(); arguments[0].click()", zoom);
  await driver.sleep(300);
  const before = await rootRect();

  const more = await el(By.css("button[aria-label='O generaci předků více']"));
  await driver.executeScript("arguments[0].click()", more);
  await driver.sleep(800);
  assert.deepEqual(await rootRect(), before);
  const fewer = await el(By.css("button[aria-label='O generaci předků méně']"));
  await driver.executeScript("arguments[0].click()", fewer);
  await driver.sleep(800);
  assert.deepEqual(await rootRect(), before);
});
