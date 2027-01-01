// Úsporné ukládání obrázků: výřez ze schránky se uloží jako JPG sám, na velký soubor z disku se
// program zeptá (jednou pro všechny, odpověď si umí zapamatovat) a už vložené obrázky, na přání
// i velké JPG, zmenší najednou v celém rodokmenu.
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { crc32, deflateSync } from "node:zlib";
import { assert, By, byText, click, containing, driver, el, gone, menu, modal, newTreeWithPerson, useApp } from "./helpers.mjs";
import { button, inTop, newBook, pickPhotos, press, saveRecord, waitPhotos } from "./records.mjs";

useApp();

/** Zrnitý obrázek jako fotka staré matriky (vymyšlený): v PNG velký, v JPG malý. */
function photoPng(seed, width = 1100, height = 800) {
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
  head[9] = 2;
  const rows = Buffer.alloc((width * 3 + 1) * height);
  let noise = seed * 7919 + 1;
  for (let i = 0; i < rows.length; i++) {
    if (i % (width * 3 + 1) === 0) continue;
    noise = (Math.imul(noise, 1103515245) + 12345) >>> 0;
    rows[i] = 200 + ((noise >>> 16) % 12);
  }
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", head),
    chunk("IDAT", deflateSync(rows, { level: 1 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-shrink-"));
const file = (name, seed) => {
  const p = path.join(dir, name);
  writeFileSync(p, photoPng(seed));
  return p;
};
const pick = (paths) => driver.executeScript("window.__mediaPick = arguments[0]", paths);
const paste = async (seed) =>
  driver.executeScript(
    `const bytes = Uint8Array.from(atob(arguments[1]), (c) => c.charCodeAt(0));
     const dt = new DataTransfer();
     dt.items.add(new File([bytes], "vyrez.png", { type: "image/png" }));
     arguments[0].dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));`,
    await inTop(By.css("[data-drop-target=record]")),
    photoPng(seed).toString("base64"),
  );
/** Druhy obrázků v rodokmenu podle okna Fotky a soubory. */
const types = () =>
  driver.executeScript(`return [...document.querySelectorAll('[aria-modal] tbody tr')].map((r) => r.children[4].textContent.trim().split(' ')[0]).sort().join()`);
const waitTypes = async (expected) => {
  await press("Tabulka");
  let last;
  await driver.wait(async () => (last = await types()) === expected, 10000).catch((e) => {
    throw Object.assign(e, { message: `mají být ${expected}, jsou ${last}\n${e.message}` });
  });
};
/** Sloupce tabulky v okně Zmenšit snímky dají dohromady řádek Celý rodokmen; vrátí ho (MB):
    velikost a úsporu zaškrtnutých skupin. */
async function addsUp() {
  const rows = await driver.executeScript(
    `const table = [...document.querySelectorAll('[aria-modal] tfoot')].at(-1).closest('table');
     return [...table.querySelectorAll('tbody tr, tfoot tr')].map((r) => [r.children[2].textContent, r.querySelector('.off') ? '' : r.children[3].textContent])`,
  );
  const tenths = rows.map((r) => r.map((s) => Math.round(parseFloat(s.replace(/[^\d,]/g, "").replace(",", ".") || "0") * 10)));
  const total = tenths.pop();
  for (const i of [0, 1]) assert.equal(tenths.reduce((n, r) => n + r[i], 0), total[i], JSON.stringify(rows));
  return total.map((n) => n / 10);
}
/** Věta po zmenšení: velikost rodokmenu předtím a potom (MB). */
async function outcome() {
  const text = await (await el(containing("Rodokmen se zmenšil z", "p"))).getText();
  const [before, after] = text.match(/\d+,\d/g).map((n) => parseFloat(n.replace(",", ".")));
  assert.ok(before - after > 0.4, text);
}
const setting = () => driver.executeScript(`return JSON.parse(localStorage.getItem("atavia.media") ?? "{}").large`);

test("výřez ze schránky se uloží jako JPG, soubor z disku podle odpovědi", async () => {
  await driver.executeScript('localStorage.removeItem("atavia.media")');
  await newTreeWithPerson();
  await click(byText("Upravit", "button"));
  await modal();
  await (await inTop(By.xpath(".//select[option[normalize-space(.)='+ Přidat událost…']]"))).sendKeys("Narození");
  await press("+ Pramen");
  await newBook("Matrika N Zhoř 1843–1890");
  await paste(1);
  await waitPhotos(1);

  // soubor z disku: zeptá se a ukáže velikost před a po; Ne ho nechá beze změny
  await pickPhotos(file("strana.png", 2));
  await el(containing("Jak uložit velký obrázek?", "h2"));
  assert.match(await (await inTop(By.css(".sizes"))).getText(), /MB → \d+ kB/);
  await press("Vložit originál");
  await waitPhotos(2);
  await driver.wait(async () => driver.executeScript("return [...document.querySelectorAll('[data-drop-target=record] img')].every((i) => i.naturalWidth === 1100)"), 10000, "fotky se nenačetly");
  assert.equal(await setting(), null);
  await saveRecord();
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));

  await menu("Rodokmen", "Fotky a soubory");
  await waitTypes("JPG,PNG");
});

test("na víc souborů se zeptá jednou a odpověď si zapamatuje", async () => {
  await pick([file("a.png", 3), file("b.png", 4)]);
  await (await inTop(button("Vložit soubory…"))).click();
  await press("Vložit (2)");
  await el(containing("2 soubory zabírají hodně místa"));
  await (await inTop(By.css("input[type=checkbox]"))).click();
  await press("Zmenšit");
  await waitTypes("JPG,JPG,JPG,PNG");
  assert.equal(await setting(), "always");

  // příště už bez dotazu
  await pick([file("c.png", 5)]);
  await (await inTop(button("Vložit soubory…"))).click();
  await press("Vložit");
  await waitTypes("JPG,JPG,JPG,JPG,PNG");

  // tentýž soubor se pozná, i když je uložený jako JPG
  await pick([path.join(dir, "a.png")]);
  await (await inTop(button("Vložit soubory…"))).click();
  await el(By.css("p.same"));
  await (await inTop(button("Zavřít"))).click();
});

test("už vložené obrázky jde zmenšit v celém rodokmenu a vrátit", async () => {
  await driver.executeScript(`localStorage.setItem("atavia.media", JSON.stringify({ shrink: "never" }))`);
  await waitTypes("JPG,JPG,JPG,JPG,PNG");
  await press("⋯ Další");
  await press("Zmenšit snímky…");
  // soubor vybraný z disku se sám nezaškrtne
  const others = await inTop(By.xpath(".//label[contains(., 'Jiné obrázky u pramenů')]/input"));
  assert.equal(await others.isSelected(), false);
  assert.equal(await (await inTop(button("Zmenšit"))).isEnabled(), false);
  await others.click();
  await addsUp();
  if (process.env.SHOT) writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");
  await press("Zmenšit");
  // záloha, převod a zhuštění souboru trvají na pomalém disku i přes deset sekund
  await el(containing("Hotovo, zmenšen 1 obrázek."), 30000);
  await outcome();
  await press("Zavřít");
  await waitTypes("JPG,JPG,JPG,JPG,JPG");

  // podruhé už není co zmenšit
  await press("⋯ Další");
  await press("Zmenšit snímky…");
  await el(containing("Není co zmenšit"));
  await press("Zavřít");
  await (await inTop(By.css("button.close"))).click();
  await gone(By.css("[aria-modal]"));

  await menu("Úpravy", "Zpět");
  await menu("Rodokmen", "Fotky a soubory");
  await waitTypes("JPG,JPG,JPG,JPG,PNG");
});

test("velké JPG se zmenší, jen když je uživatel zaškrtne", async () => {
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
  await driver.executeScript('localStorage.removeItem("atavia.media")');
  await newTreeWithPerson();
  // zrnitá strana uložená ve zbytečně vysoké kvalitě
  const page = await driver.executeAsyncScript(`
    const done = arguments[arguments.length - 1];
    const canvas = Object.assign(document.createElement("canvas"), { width: 1600, height: 1200 });
    const image = new ImageData(1600, 1200);
    let noise = 1;
    for (let i = 0; i < image.data.length; i += 4) {
      noise = (Math.imul(noise, 1103515245) + 12345) >>> 0;
      image.data.fill(150 + ((noise >>> 16) % 64), i, i + 3);
      image.data[i + 3] = 255;
    }
    canvas.getContext("2d").putImageData(image, 0, 0);
    done(canvas.toDataURL("image/jpeg", 0.96).split(",")[1]);`);
  const scan = path.join(dir, "strana.jpg");
  writeFileSync(scan, Buffer.from(page, "base64"));
  await menu("Rodokmen", "Fotky a soubory");
  const insert = async () => {
    await pick([scan]);
    await (await inTop(button("Vložit soubory…"))).click();
  };
  await insert();
  await press("Vložit");
  await waitTypes("JPG");

  await press("⋯ Další");
  await press("Zmenšit snímky…");
  const large = await inTop(By.xpath(".//label[contains(., 'Velké JPG mimo prameny')]/input"));
  assert.equal(await large.isSelected(), false);
  assert.equal(await (await inTop(button("Zmenšit"))).isEnabled(), false);
  assert.equal((await addsUp())[1], 0);
  await el(containing("Zaškrtněte, co chcete zmenšit."));
  await large.click();
  assert.ok((await addsUp())[1] > 0.4);
  await el(containing("Rodokmen se zmenší z", "p"));
  if (process.env.SHOT_JPG) writeFileSync(process.env.SHOT_JPG, await driver.takeScreenshot(), "base64");
  await press("Zmenšit");
  await el(containing("Hotovo, zmenšen 1 obrázek."), 30000);
  await outcome();
  await press("Zavřít");

  // podruhé se nenabídne a původní soubor se pozná
  await press("⋯ Další");
  await press("Zmenšit snímky…");
  await el(containing("Není co zmenšit"));
  await press("Zavřít");
  await insert();
  await el(By.css("p.same"));
  await (await inTop(button("Zavřít"))).click();
});

test("velké obrázky ze souboru GEDCOM: jedna otázka na celý soubor", async () => {
  // okno Fotky a soubory zůstalo otevřené po předchozím testu
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
  await driver.executeScript('localStorage.removeItem("atavia.media")');
  await newTreeWithPerson();
  const pages = [21, 22, 23].map((seed) => file(`gedcom-${seed}.png`, seed));
  const ged = path.join(dir, "strany.ged");
  const images = pages.map((p) => `3 OBJE\n4 FILE ${p}`).join("\n");
  writeFileSync(
    ged,
    `0 HEAD\n1 SOUR SKRIPT\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @a@ INDI\n1 REFN s1\n1 NAME Alois /Snímkový/\n1 BIRT\n2 SOUR @s@\n${images}\n0 @s@ SOUR\n1 TITL Matrika Lhota\n0 TRLR\n`,
  );
  const load = async () => {
    await driver.executeScript("window.__mergePick = arguments[0]", ged);
    await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
    await click(byText("Pokračovat", "button"));
    await click(byText("Spojit rodokmeny", "button"));
  };
  await load();
  await el(containing("3 soubory zabírají hodně místa"));
  await click(byText("Zmenšit", "button"));
  await gone(By.css("[aria-modal]"));
  await menu("Rodokmen", "Fotky a soubory");
  await waitTypes("JPG,JPG,JPG");
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));

  // tentýž soubor podruhé: obrázky se poznají a program se neptá
  await load();
  await el(containing("V souboru není nic nového"));
  await gone(By.css("[aria-modal]"));
});
