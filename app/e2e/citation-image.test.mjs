// Obrázek z fotek jako pramen: v detailu fotky „+ Pramen“ (osoba, událost, nový pramen),
// náhled obrázku u pramene na kartě a jeho zvětšení. Systémový dialog pro výběr souboru
// nejde ovládat, cesta se podstrčí přes window (jako v media.test.mjs).
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

// Nejmenší platný obrázek PNG 1×1 (syntetická data).
const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
);
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-cite-"));
const scan = path.join(dir, "matrika narozených.png");
writeFileSync(scan, PNG);

const top = async () => {
  const all = await driver.findElements(By.css("[aria-modal]"));
  return all.at(-1);
};
/** Prvek v nejvrchnějším okně (detail fotky má nad sebou okno pramene). */
async function inTop(locator, timeout = 10000) {
  return driver.wait(async () => {
    try {
      return await (await top()).findElement(locator);
    } catch (e) {
      if (e.name === "NoSuchElementError" || e.name === "StaleElementReferenceError") return false;
      throw e;
    }
  }, timeout);
}

test("obrázek z fotek jako pramen k narození", async () => {
  await newTreeWithPerson();
  // narození, aby bylo k čemu pramen přiřadit
  await click(byText("Upravit", "button"));
  await modal();
  await (await inTop(By.xpath(".//select[option[normalize-space(.)='+ Přidat událost…']]"))).sendKeys("Narození");
  await (await inTop(By.css("input.date"))).sendKeys("12.3.1890");
  await (await inTop(By.xpath(".//footer//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("12.3.1890"));

  // výřez z matriky mezi fotkami osoby
  await driver.executeScript("window.__mediaPick = arguments[0]", [scan]);
  await click(byText("+ Vložit…", "button"));
  await modal();
  await (await inTop(By.xpath(".//button[normalize-space(.)='Vložit']"))).click();
  await gone(By.css("[aria-modal]"));
  await click(containing("matrika narozených", "button"));
  await modal();

  // detail fotky: + Pramen
  await (await inTop(By.xpath(".//button[normalize-space(.)='+ Pramen']"))).click();
  await el(containing("Obrázek jako pramen"));
  const event = await inTop(By.xpath(".//label[contains(., 'K čemu pramen patří')]//select"));
  await driver.wait(async () => (await event.getAttribute("value")) !== "", 5000, "události osoby se nenačetly");
  const label = await driver.executeScript("return arguments[0].selectedOptions[0].textContent", event);
  assert.match(label, /Narození 12\.3\.1890/);
  // pramen ještě není: založit nový
  await (await inTop(By.xpath(".//label[contains(., 'Pramen')]//select"))).sendKeys("Nový pramen…");
  await (await inTop(By.css('input[placeholder^="např. Matrika"]'))).sendKeys("Matrika N 1880–1900");
  await (await inTop(By.xpath(".//button[normalize-space(.)='Uložit']"))).click();
  await gone(containing("Nový pramen", "h2"));
  await (await inTop(By.css('input[placeholder="Strana, folio, zápis"]'))).sendKeys("fol. 12");
  await (await inTop(By.xpath(".//button[normalize-space(.)='Přidat pramen']"))).click();
  await gone(containing("Obrázek jako pramen"));
  await (await inTop(By.xpath(".//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));

  // na kartě u narození: pramen se stranou a náhled obrázku
  await el(containing("Matrika N 1880–1900, fol. 12"));
  const thumb = await el(By.css(".citation button.img img"));
  await driver.wait(async () => (await driver.executeScript("return arguments[0].naturalWidth", thumb)) > 0, 5000);
  await click(By.css(".citation button.img"));
  // zvětšení v prohlížeči fotek (Esc zavře)
  await el(By.css(".stage img"));
  await click(By.css(".viewer button.close"));
  await gone(By.css(".stage img"));
});
