// Možné duplicity: nalezení dvojice Jan / Johann, sloučení, Zpět a „Sloučit s jinou osobou…“ z karty osoby.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, useApp, cardMore } from "./helpers.mjs";
import { familyTree, openTool } from "./search-data.mjs";

useApp();

async function addJohann() {
  await click(containing("Přidat sourozence", "button"));
  await modal();
  const g = await inModal(By.css('input[placeholder="Jméno"]'));
  await g.clear();
  await g.sendKeys("Johann");
  const s = await inModal(By.css('input[placeholder="Příjmení"]'));
  await s.clear();
  await s.sendKeys("Testovací");
  await (await inModal(By.css("input.date"))).sendKeys("1900");
  await (await inModal(By.css('input[placeholder="Místo"]'))).sendKeys("Třebíč");
  await (await inModal(By.xpath(".//label[contains(., 'muž')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("3 z 3 osob"));
}

test("možné duplicity najdou variantu jména a sloučí osoby", async () => {
  await familyTree();
  await addJohann();

  await openTool("Možné duplicity…");
  await el(containing("varianta jména"));
  await el(containing("stejní rodiče"));
  // ID se ukazují, jen když jsou zapnutá v seznamu osob
  const ids = () => driver.findElements(By.xpath("//ul[contains(@class, 'pairs')]//div[contains(@class, 'muted') and contains(., 'ID ')]"));
  assert.equal((await ids()).length, 0);
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.executeScript("localStorage.setItem('list', JSON.stringify({ ...JSON.parse(localStorage.getItem('list') ?? '{}'), showId: true }))");
  await openTool("Možné duplicity…");
  await el(containing("varianta jména"));
  assert.equal((await ids()).length, 2);
  await (await inModal(byText("Porovnat a sloučit…", "button"))).click();
  await el(containing("Sloučit dvě osoby"));
  await el(containing("Ponechat"));
  assert.equal((await driver.findElements(By.xpath("//tr[contains(@class, 'who')]//div[starts-with(., 'ID ')]"))).length, 2);
  await driver.executeScript("localStorage.setItem('list', JSON.stringify({ ...JSON.parse(localStorage.getItem('list') ?? '{}'), showId: false }))");
  await (await inModal(byText("Sloučit", "button"))).click();
  await el(containing("nenašly žádné osoby"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("2 z 2 osob"));

  // celé sloučení je jeden krok Zpět
  await click(By.css('button[title^="Zpět:"]'));
  await el(containing("3 z 3 osob"));
});

test("sloučit s… z karty osoby a nejsou totožné", async () => {
  // pokračuje rodokmenem z předchozího testu (Jan, Johann, Josef)
  await openTool("Možné duplicity…");
  await (await inModal(byText("Nejsou totožné", "button"))).click();
  await el(containing("nenašly žádné osoby"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  const name = await (await el(By.css("h1"))).getText();
  const other = name.includes("Johann") ? "Jan" : "Johann";
  await cardMore("Sloučit s jinou osobou…");
  await modal();
  await (await inModal(By.css('input[type="search"]'))).sendKeys(other);
  await (await inModal(By.xpath(`.//li/button[contains(., '${other}')]`))).click();
  await (await inModal(byText("Pokračovat", "button"))).click();
  await el(containing("Sloučit dvě osoby"));
  await (await inModal(byText("Sloučit", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("2 z 2 osob"));
});
