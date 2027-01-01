// Náhled v okně Tisk a export: jedna stránka, listy k slepení s okraji, plakát, obrázek a zkratka Ctrl P. Syntetická data.
import { test } from "node:test";
import { assert, By, ancestorsTree, byText, click, driver, el, gone, inModal, Key, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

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
  assert.match(await size(), /A4 na (výšku|šířku)\.\s+Šedý okraj zůstane prázdný\.\s+Písmo údajů na papíru: asi/);
  assert.equal(await count(".margin"), 1);

  // jiný nadpis překreslí obrázek, prázdný ho zmenší
  const before = await driver.executeScript("return document.querySelector('[data-print-preview] image').getAttribute('href')");
  const heading = await inModal(By.css("label.row input"));
  await heading.sendKeys(" X");
  await driver.wait(async () => (await driver.executeScript("return document.querySelector('[data-print-preview] image').getAttribute('href')")) !== before, 10000);

  await (await inModal(By.css("input[value='tiled']"))).click();
  const percent = await inModal(By.css("input[max='400']"));
  await percent.clear();
  await percent.sendKeys("400");
  await driver.wait(async () => (await count(".margin")) > 1, 5000, "jednotlivé listy");
  const sheets = async () => {
    const [, n, cols, rows] = /Vyjde (\d+) \S+ \((\d+) × (\d+)\)/.exec(await size()).map(Number);
    assert.equal(cols * rows, n);
    return n;
  };
  const narrow = await sheets();
  // každý list zvlášť, s číslem a se svým kouskem stromu
  assert.deepEqual([await count(".margin"), await count(".page"), await count("image")], [narrow, narrow, narrow]);
  assert.match(await size(), /Slepené listy budou mít [\d,]+ × [\d,]+ cm\.\s+Šedý okraj/);
  // širší okraj je vidět a listů přibude
  const margin = await inModal(By.css("input[max='50']"));
  const inner = () => driver.executeScript("const r = (s) => document.querySelector(`[data-print-preview] ${s}`).getBoundingClientRect().width; return r('.inner') / r('.margin')");
  const wide = await inner();
  await margin.clear();
  await margin.sendKeys("50");
  await driver.wait(async () => (await inner()) < wide - 0.1, 5000, "širší okraj v náhledu");
  assert.ok((await sheets()) > narrow);
  await margin.clear();
  await margin.sendKeys("10");

  await (await inModal(By.css("input[value='poster']"))).click();
  await driver.wait(async () => (await count(".margin")) === 1, 5000);
  const [, width, height] = /Plakát bude velký (\d+) × (\d+) mm/.exec(await size());
  // obrys A4 pro srovnání má jen opravdu velký plakát
  assert.equal(await count(".a4"), width * height > 2.5 * 210 * 297 ? 1 : 0);

  // u obrázku jsou jen jeho volby a náhled je bez papíru
  const target = async (value) => (await inModal(By.css(`input[name='print-target'][value='${value}']`))).click();
  await target("image");
  assert.match(await (await inModal(By.css("[data-png-size]"))).getText(), /Obrázek PNG: .* bodů/);
  assert.deepEqual([await count(".margin"), await count("image")], [0, 1]);
  for (const gone_ of ["input[value='poster']", "option[value='A4']", "input[max='50']"]) {
    assert.equal((await driver.findElements(By.css(`[aria-modal] ${gone_}`))).length, 0, gone_);
  }
  await inModal(byText("Uložit obrázek…", "button"));
  await (await inModal(By.css("input[value='svg']"))).click();
  await gone(By.css("[data-png-size]"));
  await (await inModal(By.css("input[value='png']"))).click();
  await target("pdf");
  await inModal(byText("Uložit PDF…", "button"));
  assert.equal((await driver.findElements(byText("Tisknout…", "button"))).length, 0);
  // Ctrl P v okně přepne zpátky na tisk
  await driver.actions().keyDown(Key.CONTROL).sendKeys("p").keyUp(Key.CONTROL).perform();
  await inModal(byText("Tisknout…", "button"));

  // okno si volby pamatuje: vrátit výchozí
  const again = await inModal(By.css("input[max='400']"));
  await again.clear();
  await again.sendKeys("60");
  await (await inModal(By.css("input[value='fit']"))).click();
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));

  // Ctrl P otevře tisk zobrazeného stromu, z karty přejde na strom osoby
  await click(By.css("[data-view=card]"));
  await driver.actions().keyDown(Key.CONTROL).sendKeys("p").keyUp(Key.CONTROL).perform();
  await ready();
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.actions().keyDown(Key.CONTROL).sendKeys("p").keyUp(Key.CONTROL).perform();
  await ready();
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));
});
