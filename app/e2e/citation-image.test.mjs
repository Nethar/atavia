// Fotka z Fotek a dokumentů jako pramen: v detailu fotky „+ Pramen“ otevře okno zápisu s touto
// fotkou, na kartě je pak náhled a klepnutí otevře zápis se zvětšením fotky.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, modal, newTreeWithPerson, useApp } from "./helpers.mjs";
import { button, fact, field, imageFolder, inTop, newBook, press, saveRecord } from "./records.mjs";

useApp();

const scan = imageFolder("cite")("matrika narozených.png");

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
  await press("+ Pramen");
  await el(containing("Zápis z pramene", "h2"));
  // bez zaškrtnutého údaje není co uložit
  assert.equal(await (await inTop(button("Uložit"))).isEnabled(), false);
  await (await fact("Narození 12.3.1890")).click();
  await newBook("Matrika N 1880–1900");
  await (await field("Strana")).sendKeys("fol. 12");
  await saveRecord();
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));

  // na kartě u narození: pramen se stranou a náhled fotky
  await el(containing("Matrika N 1880–1900, fol. 12"));
  const thumb = await el(By.css(".citation button.img img"));
  await driver.wait(async () => (await driver.executeScript("return arguments[0].naturalWidth", thumb)) > 0, 5000);
  await click(By.css(".citation button.img"));
  await press("Zvětšit");
  await el(By.css(".stage img"));
  await click(By.css(".viewer button.close"));
  await gone(By.css(".stage img"));
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
});
