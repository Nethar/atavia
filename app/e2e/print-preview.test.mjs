// Náhled v okně Tisk a export: jedna stránka, listy k slepení, plakát a volby obrázku PNG. Syntetická data.
import { test } from "node:test";
import { assert, By, ancestorsTree, byText, click, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const ready = () => el(By.css("[aria-modal] [data-print-preview='ready']"));
const count = (css) => driver.executeScript("return document.querySelectorAll(arguments[0]).length", `[data-print-preview] ${css}`);
const size = async () => (await inModal(By.css("[data-print-size]"))).getText();
/** Strom v náhledu se opravdu vykreslil (obrázek z jádra jde načíst) a leží uvnitř papíru. */
const drawn = () =>
  driver.executeAsyncScript(`const done = arguments[arguments.length - 1], image = document.querySelector("[data-print-preview] image"),
    p = document.querySelector("[data-print-preview] .paper").getBoundingClientRect(), r = image.getBoundingClientRect(), i = new Image();
    i.onload = () => done({ w: i.naturalWidth, inside: r.width > 20 && r.left >= p.left - 1 && r.right <= p.right + 1 && r.top >= p.top - 1 && r.bottom <= p.bottom + 1 });
    i.onerror = () => done({ w: 0 }); i.src = image.getAttribute("href");`);

test("náhled ukáže stránku, spoje listů, plakát a volby obrázku", async () => {
  await newTreeWithPerson();
  for (const [button, given] of [["+ Přidat otce", "Josef"], ["+ Přidat matku", "Marie"]]) {
    await click(byText(button, "button"));
    await modal();
    await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
    await (await inModal(byText("Přidat", "button"))).click();
    await gone(By.css("[aria-modal]"));
  }
  await click(By.css("[data-view=tree]"));
  await ancestorsTree();
  // volby okna si program pamatuje i z jiných testů
  await driver.executeScript("localStorage.removeItem('print')");
  await click(By.css("[data-tree-print]"));
  await ready();
  const one = await drawn();
  assert.ok(one.w > 100 && one.inside, JSON.stringify(one));
  assert.match(await size(), /A4 na (výšku|šířku)\.\s+Písmo údajů na papíru: asi/);
  assert.equal(await count(".joint"), 0);

  // jiný nadpis překreslí obrázek, prázdný ho zmenší
  const before = await driver.executeScript("return document.querySelector('[data-print-preview] image').getAttribute('href')");
  const heading = await inModal(By.css(".form input"));
  await heading.sendKeys(" X");
  await driver.wait(async () => (await driver.executeScript("return document.querySelector('[data-print-preview] image').getAttribute('href')")) !== before, 10000);

  await (await inModal(By.css("input[value='tiled']"))).click();
  const percent = await inModal(By.css("input[max='400']"));
  await percent.clear();
  await percent.sendKeys("400");
  await driver.wait(async () => (await count(".joint")) > 0, 5000, "spoje listů");
  const text = await size();
  const [, sheets, cols, rows] = /Vyjde (\d+) \S+ \((\d+) × (\d+)\)/.exec(text);
  assert.equal(await count(".joint"), cols - 1 + (rows - 1));
  assert.equal(await count(".page"), Number(sheets));
  assert.match(text, /Slepené listy budou mít [\d,]+ × [\d,]+ cm/);
  assert.ok((await drawn()).inside);

  await (await inModal(By.css("input[value='poster']"))).click();
  await gone(By.css("[data-print-preview] .joint"));
  const [, width, height] = /Plakát bude velký (\d+) × (\d+) mm/.exec(await size());
  // obrys A4 pro srovnání má jen opravdu velký plakát
  assert.equal(await count(".a4"), width * height > 2.5 * 210 * 297 ? 1 : 0);

  // volby obrázku se ukážou až po klepnutí na Obrázek PNG…, náhled je pak bez papíru
  assert.equal((await driver.findElements(By.css("[data-png-size]"))).length, 0);
  await (await inModal(byText("Obrázek PNG…", "button"))).click();
  assert.match(await (await inModal(By.css("[data-png-size]"))).getText(), /Obrázek PNG: .* bodů/);
  await inModal(byText("Uložit obrázek…", "button"));
  assert.equal(await count(".a4"), 0);
  await (await inModal(byText("Obrázek PNG…", "button"))).click();
  await gone(By.css("[data-png-size]"));

  // okno si volby pamatuje: vrátit výchozí
  await percent.clear();
  await percent.sendKeys("60");
  await (await inModal(By.css("input[value='fit']"))).click();
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));
});
