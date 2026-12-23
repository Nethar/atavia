// Okno „Zápis z pramene“: fotka vložená u události, červený rámeček, údaje, které zápis dokládá
// (i u rodičů), dokument bez knihy, zápis jen s textem a filtry v okně Prameny.
import { test } from "node:test";
import { writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";
import { assert, By, Key, click, containing, driver, el, gone, menu, modal, useApp } from "./helpers.mjs";
import { button, addRecord, chosenSource, fact, field, imageFolder, inTop, newBook, openEvent, openRow, pasteImage, pickPhotos, pickSource, press, saveRecord, waitPhotos, waitRows } from "./records.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

/** Šedý obrázek PNG dané velikosti: do obrázku 1×1 by rámeček nešel nakreslit. */
function grayPng(width, height) {
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc32(body), body.length + 4);
    return out;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head[8] = 8;
  const row = Buffer.alloc(width + 1, 200);
  row[0] = 0;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", head),
    chunk("IDAT", deflateSync(Buffer.concat(Array(height).fill(row)))),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const pagePhoto = imageFolder("okno")("stránka.png");
writeFileSync(pagePhoto, grayPng(600, 400));

const BOOK = "Matrika N Třebíč 1890–1910";
const frame = () =>
  driver.executeScript(`const f = document.querySelector('[data-frame]');
    return f && ['left', 'top', 'width', 'height'].map((k) => Math.round(parseFloat(f.style[k])))`);
const near = (a, b) => a.every((v, i) => Math.abs(v - b[i]) <= 3);

test("rámeček na stránce matriky a údaje, které zápis dokládá", async () => {
  await familyTree();
  // dál se osoba upravuje přímo na kartě
  await driver.executeScript(`localStorage.setItem("cardEditInline", "1");
    window.dispatchEvent(new StorageEvent("storage", { key: "cardEditInline" }));`);
  await click(containing("Testovací Jan", "button"));
  await el(containing("Jan Testovací", "h1"));
  await openEvent("Narození");
  await addRecord();
  await pickPhotos(pagePhoto);
  await waitPhotos(1);
  await inTop(containing("Klepnutím fotku zvětšíte. Rámeček"));
  const photo = await inTop(By.css(".photo img"));
  await driver.wait(async () => (await photo.getRect()).height > 100, 5000, "fotka se nenačetla");

  const { width, height } = await photo.getRect();
  const at = (x, y) => ({ origin: photo, x: Math.round(width * (x - 0.5)), y: Math.round(height * (y - 0.5)) });
  const cursor = async (x, y) => {
    await driver.actions().move(at(x, y)).perform();
    return driver.executeScript(`const r = arguments[0].getBoundingClientRect();
      return getComputedStyle(document.elementFromPoint(r.left + r.width * arguments[1], r.top + r.height * arguments[2])).cursor`, photo, x, y);
  };
  const zoomed = async () => (await driver.findElements(By.css(".stage img"))).length > 0;

  // běžně fotka jen zvětšuje a tažením rámeček nevznikne
  assert.equal(await cursor(0.5, 0.5), "zoom-in");
  await press("▭ Označit zápis");
  await inTop(containing("Táhněte myší přes zápis"));
  assert.equal(await cursor(0.5, 0.5), "crosshair");
  // tažení myší: od čtvrtiny do tří čtvrtin fotky
  await driver.actions().move(at(0.25, 0.25)).press().move(at(0.5, 0.5)).move(at(0.75, 0.75)).release().perform();
  assert.ok(near(await frame(), [25, 25, 50, 50]), `rámeček ${await frame()}`);
  // po nakreslení úprava skončí: lupa je všude, i v rámečku, a rámeček nejde omylem posunout
  assert.equal(await zoomed(), false, "dokreslení fotku zvětšilo");
  await inTop(button("▭ Upravit rámeček"));
  assert.deepEqual([await cursor(0.5, 0.5), await cursor(0.1, 0.1)], ["zoom-in", "zoom-in"]);
  assert.equal((await driver.findElements(By.css(".grip"))).length, 0);
  await driver.actions().move(at(0.5, 0.5)).click().perform();
  await driver.wait(zoomed, 5000, "klepnutí do rámečku fotku nezvětšilo");
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await driver.wait(async () => !(await zoomed()), 5000, "zvětšená fotka se nezavřela");
  await press("▭ Upravit rámeček");
  assert.deepEqual([await cursor(0.5, 0.5), await cursor(0.1, 0.1), await cursor(0.75, 0.75)], ["move", "crosshair", "nwse-resize"]);
  // za roh se rámeček zmenší a za vnitřek posune; fotka se přitom nesmí označit jako text
  const grip = await inTop(By.css(".grip.rb"));
  await driver.actions().move({ origin: grip }).press().move({ origin: grip, x: Math.round(-width * 0.1), y: Math.round(-height * 0.1) }).release().perform();
  assert.ok(near(await frame(), [25, 25, 40, 40]), `zmenšený rámeček ${await frame()}`);
  await driver.actions().move(at(0.45, 0.45)).press().move(at(0.5, 0.5)).move(at(0.55, 0.55)).release().perform();
  assert.ok(near(await frame(), [35, 35, 40, 40]), `posunutý rámeček ${await frame()}`);
  assert.equal(await driver.executeScript("return getComputedStyle(arguments[0]).webkitUserSelect", photo), "none", "fotka jde označit jako text");
  assert.equal(await driver.executeScript("return getSelection().type === 'Range'"), false, "tažením se něco označilo");
  await driver.actions().move(at(0.5, 0.5)).click().perform();
  assert.equal(await zoomed(), false, "klepnutí při úpravě fotku zvětšilo");
  // Escape skončí jen úpravu, okno zůstane
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await press("▭ Upravit rámeček");
  await press("Hotovo");
  assert.equal(await cursor(0.5, 0.5), "zoom-in");
  // zrušit a označit tlačítkem
  await press("Zrušit rámeček");
  assert.equal(await frame(), null);
  // tlačítko jen vyzve k tažení; pouhé klepnutí rámeček neudělá a fotku nezvětší
  await press("▭ Označit zápis");
  await inTop(By.css(".photo .call"));
  assert.equal(await frame(), null, "rámeček vznikl bez tažení");
  await photo.click();
  assert.equal(await frame(), null, "rámeček vznikl klepnutím");
  assert.equal((await driver.findElements(By.css(".stage img"))).length, 0, "klepnutí fotku zvětšilo");
  await driver.actions().move(at(0.25, 0.25)).press().move(at(0.5, 0.5)).move(at(0.75, 0.75)).release().perform();

  await gone(By.css(".photo .call"));
  // klávesnicí: rámeček vznikne hned a upraví se šipkami
  await press("Zrušit rámeček");
  await driver.executeScript("arguments[0].focus()", await inTop(button("▭ Označit zápis")));
  await driver.actions().sendKeys(Key.ENTER).perform();
  await driver.wait(async () => (await frame()) !== null, 5000, "klávesnicí rámeček nevznikl");
  const placed = await frame();
  await driver.actions().sendKeys(Key.ARROW_DOWN, Key.ARROW_DOWN).perform();
  await driver.actions().keyDown(Key.SHIFT).sendKeys(Key.ARROW_LEFT).keyUp(Key.SHIFT).perform();
  const moved = await frame();
  assert.deepEqual([moved[1] - placed[1], moved[2] - placed[2]], [2, -1], `šipky: ${placed} → ${moved}`);
  await driver.actions().sendKeys(Key.ENTER).perform();
  await inTop(button("▭ Upravit rámeček"));
  await press("Zrušit rámeček");
  await press("▭ Označit zápis");
  await driver.actions().move(at(0.25, 0.25)).press().move(at(0.5, 0.5)).move(at(0.75, 0.75)).release().perform();

  await newBook(BOOK);
  await (await field("Strana")).sendKeys("fol. 12");
  // údaj, u kterého se okno otevřelo, je zaškrtnutý; k tomu narození otce
  assert.equal(await (await fact("Narození 1900")).isSelected(), true);
  await inTop(containing("Otec Josef Testovací"));
  await (await fact("Narození 1950")).click();
  await saveRecord();
  await waitRows((r) => r.length === 1 && r[0][0] === BOOK && r[0][1].includes("i u dalších osob (1)") && r[0][2], "řádek zápisu nesedí");

  // rámeček i zaškrtnutí zůstaly
  await openRow(0);
  await waitPhotos(1);
  assert.ok(near(await frame(), [25, 25, 50, 50]), `uložený rámeček ${await frame()}`);
  await driver.wait(async () => (await fact("Narození 1950")).isSelected(), 5000, "narození otce není zaškrtnuté");
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
});

test("fotka vložená u události otevře okno zápisu a dokument nepotřebuje knihu", async () => {
  await pasteImage(await el(By.css(".records .paste")));
  await waitPhotos(1);
  await pickSource("Dokument");
  await press("Rodný list");
  await (await field("Kde je uložený")).sendKeys("doma");
  await inTop(containing("Uloží se jako „Rodný list, Jan Testovací 1900“."));
  await saveRecord();
  await waitRows((r) => r.length === 2 && r[1][0] === "Rodný list, Jan Testovací 1900" && r[1][2], "dokument nesedí");
});

test("zápis jen s textem se uloží bez knihy, doplní se v okně Prameny a jde filtrovat", async () => {
  await addRecord();
  assert.equal(await (await inTop(button("Uložit"))).isEnabled(), false, "prázdný zápis nejde uložit");
  await (await inTop(By.css("textarea"))).sendKeys("Vyprávění babičky o povodni");
  await saveRecord();
  await waitRows((r) => r.length === 3 && r[2][0] === "Vyprávění babičky o povodni", "zápis s textem nesedí");
  // karta se ukládá sama; zápis se v okně Prameny objeví až po uložení
  await driver.sleep(1200);

  await menu("Rodokmen", "Prameny…");
  await modal();
  const books = () => driver.executeScript("return [...document.querySelectorAll('[aria-modal] .list li button:not(.loose):not(.clear) .title')].map((e) => e.textContent.replace('📄', '').trim())");
  const waitBooks = async (list) => {
    try {
      await driver.wait(async () => JSON.stringify(await books()) === JSON.stringify(list), 5000);
    } catch {
      assert.deepEqual(await books(), list);
    }
  };
  const DOC = "Rodný list, Jan Testovací 1900";
  await waitBooks([BOOK, DOC]);
  await press("N");
  await waitBooks([BOOK]);
  await press("N");
  await press("Dokumenty");
  await waitBooks([DOC]);
  await press("Dokumenty");
  const year = await inTop(By.css("input.year"));
  await year.sendKeys("1750");
  await waitBooks([]);
  await press("Zobrazit všechny");
  await waitBooks([BOOK, DOC]);
  // hledání podle osoby, které se zápis týká
  await (await inTop(By.css("input[type=search]"))).sendKeys("josef");
  await waitBooks([BOOK]);

  await (await inTop(By.css("button.loose"))).click();
  await (await inTop(By.css("li.record .tile"))).click();
  await inTop(By.css("[data-source-picker]"));
  // nová kniha a dokument jsou nahoře a neposouvají se; při psaní Enter vezme nalezenou knihu
  const picker = await inTop(By.css("[data-source-picker]"));
  await picker.click();
  const options = () => driver.executeScript("return [...document.querySelectorAll('[role=listbox] [role=option] .name')].map((o) => o.textContent)");
  await driver.wait(async () => (await options()).length === 3, 5000, "nabídka pramenů se nenačetla");
  assert.deepEqual(await options(), ["+ Nová kniha nebo jiný pramen…", "📄 Dokument", BOOK]);
  await picker.sendKeys("Třebíč");
  assert.equal(await driver.executeScript("return document.querySelector('[role=listbox] [aria-selected=true] .name').textContent"), BOOK);
  await picker.sendKeys(Key.ENTER);
  assert.equal(await chosenSource(), BOOK);
  await saveRecord();
  await gone(By.css("button.loose"));
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
});

test("úprava pramene nenechá v okně Prameny prázdný filtr", async () => {
  await menu("Rodokmen", "Prameny…");
  await modal();
  const DOC = "Rodný list, Jan Testovací 1900";
  const books = () => driver.executeScript("return [...document.querySelectorAll('[aria-modal] .list li button:not(.loose):not(.clear) .title')].map((e) => e.textContent.replace('📄', '').trim())");
  const archive = () => driver.executeScript("return document.querySelector('[aria-modal] .filters select').value");
  const waitList = async (list, name) => {
    try {
      await driver.wait(async () => JSON.stringify([await books(), await archive()]) === JSON.stringify([list, name]), 5000);
    } catch {
      assert.deepEqual([await books(), await archive()], [list, name]);
    }
  };
  const edit = async (label, text) => {
    await press("Upravit");
    const input = await field(label);
    await driver.executeScript("arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('input', { bubbles: true }))", input, text);
    await press("Hotovo");
  };
  const open = async (title) => (await inTop(By.xpath(`.//li/button[contains(., '${title}')]`))).click();
  const choose = async (name) => (await inTop(By.xpath(`.//select/option[@value='${name}']`))).click();

  // přejmenovaný archiv zůstane vybraný pod novým názvem
  await open(BOOK);
  await edit("Archiv", "MZA");
  await waitList([BOOK, DOC], "");
  await choose("MZA");
  await waitList([BOOK], "MZA");
  await edit("Archiv", "MZA Brno");
  await waitList([BOOK], "MZA Brno");
  // smazaný název archivu filtr zruší
  await edit("Archiv", "");
  await waitList([BOOK, DOC], "");
  // pramen, který po úpravě do filtru nepatří, zůstane vidět do změny filtru
  await press("N");
  await waitList([BOOK], "");
  await press("Upravit");
  await (await inTop(By.xpath(".//button[@aria-pressed and contains(., 'oddaní')]"))).click();
  await (await inTop(By.xpath(".//button[@aria-pressed and contains(., 'narození')]"))).click();
  await press("Hotovo");
  await inTop(button("Upravit"));
  await driver.sleep(300);
  assert.equal((await books()).length, 1, "upravený pramen ze seznamu zmizel");
  await press("O");
  await press("N");
  assert.equal((await books()).length, 1, "pramen není mezi oddanými");
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
});
