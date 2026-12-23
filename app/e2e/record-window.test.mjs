// Okno „Zápis z pramene“: fotka vložená u události, červený rámeček, údaje, které zápis dokládá
// (i u rodičů), dokument bez knihy, zápis jen s textem a filtry v okně Prameny.
import { test } from "node:test";
import { writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";
import { assert, By, click, containing, driver, el, gone, menu, modal, useApp } from "./helpers.mjs";
import { button, addRecord, fact, field, imageFolder, inTop, newBook, openEvent, openRow, pasteImage, pickPhotos, pickSource, press, saveRecord, waitPhotos, waitRows } from "./records.mjs";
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
  await inTop(containing("Táhněte myší přes zápis"));
  const photo = await inTop(By.css(".photo img"));
  await driver.wait(async () => (await photo.getRect()).height > 100, 5000, "fotka se nenačetla");

  // tažení myší: od čtvrtiny do tří čtvrtin fotky
  const { width, height } = await photo.getRect();
  const at = (x, y) => ({ origin: photo, x: Math.round(width * (x - 0.5)), y: Math.round(height * (y - 0.5)) });
  await driver.actions().move(at(0.25, 0.25)).press().move(at(0.5, 0.5)).move(at(0.75, 0.75)).release().perform();
  assert.ok(near(await frame(), [25, 25, 50, 50]), `rámeček ${await frame()}`);
  // zrušit a označit tlačítkem
  await press("Zrušit rámeček");
  assert.equal(await frame(), null);
  await press("▭ Označit zápis");
  assert.ok(await frame());
  await press("Zrušit rámeček");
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
  await pickSource(BOOK, "Třebíč");
  await saveRecord();
  await gone(By.css("button.loose"));
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
});
