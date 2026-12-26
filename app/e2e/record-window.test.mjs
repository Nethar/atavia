// Okno „Zápis z pramene“: fotka vložená u události, červený rámeček, údaje, které zápis dokládá
// (i u rodičů), dokument bez knihy, zápis jen s textem a filtry v okně Prameny.
import { test } from "node:test";
import { Origin } from "selenium-webdriver";
import { writeFileSync } from "node:fs";
import { assert, By, Key, click, containing, driver, el, gone, menu, modal, useApp } from "./helpers.mjs";
import { button, addRecord, chosenSource, fact, field, grayPng, imageFolder, inTop, newBook, openEvent, openRow, pasteImage, pasteOutside, pickPhotos, pickSource, press, saveRecord, waitPhotos, waitRows } from "./records.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const pagePhoto = imageFolder("okno")("stránka.png");
writeFileSync(pagePhoto, grayPng(600, 400));

const BOOK = "Matrika N Třebíč 1890–1910";
const frame = () =>
  driver.executeScript(`const f = document.querySelector('[data-frame]');
    return f && ['left', 'top', 'width', 'height'].map((k) => Math.round(parseFloat(f.style[k])))`);
/** Hvězdičky u zaškrtnutých údajů: plná je u hlavní události. */
const stars = () =>
  driver.executeScript(`return [...document.querySelectorAll(".star")].map((b) => b.firstChild.textContent + " " + b.closest(".fact").querySelector("label").textContent.trim())`);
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
  // pravé tlačítko nabídne kopírování celé fotky; Escape zavře jen nabídku
  await driver.executeScript(`const write = navigator.clipboard.write.bind(navigator.clipboard);
    navigator.clipboard.write = async (items) => {
      const bitmap = await createImageBitmap(await items[0].getType("image/png"));
      window.__copied = [bitmap.width, bitmap.height];
      return write(items);
    };`);
  // jen událost: po skutečném pravém tlačítku ho ovladač WebKitu dál hlásí stisknuté a tažení nejde
  const rightClick = () =>
    driver.executeScript(`const r = arguments[0].getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2;
      document.elementFromPoint(x, y).dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: x, clientY: y }));`, photo);
  const copy = By.xpath("//div[@role='menu']//button[normalize-space(.)='Kopírovat do schránky']");
  await rightClick();
  await el(copy);
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(copy);
  await rightClick();
  await click(copy);
  await el(containing("Zkopírováno do schránky"));
  assert.deepEqual(await driver.executeScript("return window.__copied"), [600, 400]);

  const zoomed = async () => (await driver.findElements(By.css(".stage img"))).length > 0;

  /** Přes fotku nesmí být žádný text ani ztmavení a pokyn musí být vidět nad ní. */
  const clear = async (hint) => {
    await inTop(containing(hint));
    const p = await inTop(By.css(".hint.top"));
    assert.ok((await p.getText()).includes(hint));
    const [text, dark, above] = await driver.executeScript(`const box = arguments[0].parentElement;
      return [box.textContent.trim(), [...box.children].some((x) => { const c = getComputedStyle(x); return c.boxShadow !== "none" || (x.tagName !== "IMG" && c.backgroundColor !== "rgba(0, 0, 0, 0)"); }),
        arguments[1].getBoundingClientRect().bottom <= box.getBoundingClientRect().top]`, photo, p);
    assert.deepEqual([text, dark, above], ["", false, true]);
  };
  const drawFrame = async () => driver.actions().move(at(0.25, 0.25)).press().move(at(0.5, 0.5)).move(at(0.75, 0.75)).release().perform();
  const escape = () => driver.actions().sendKeys(Key.ESCAPE).perform();

  // bez rámečku fotka jen zvětšuje a tažením rámeček nevznikne
  assert.equal(await cursor(0.5, 0.5), "zoom-in");
  const top = (await photo.getRect()).y;
  const row = await driver.executeScript("return document.querySelector('.buttons').offsetHeight");
  await press("▭ Označit zápis");
  await clear("Táhněte myší přes zápis");
  assert.equal((await photo.getRect()).y, top, "fotka při přepnutí poskočila");
  assert.equal(await cursor(0.5, 0.5), "crosshair");
  // pouhé klepnutí rámeček neudělá a fotku nezvětší
  await photo.click();
  assert.equal(await frame(), null, "rámeček vznikl klepnutím");
  assert.equal(await zoomed(), false, "klepnutí při označování fotku zvětšilo");
  // tažení myší: od čtvrtiny do tří čtvrtin fotky
  await drawFrame();
  assert.ok(near(await frame(), [25, 25, 50, 50]), `rámeček ${await frame()}`);
  assert.equal(await zoomed(), false, "dokreslení fotku zvětšilo");
  await inTop(button("▭ Označit znovu"));
  await inTop(containing("Rámeček posunete tažením"));
  assert.equal((await photo.getRect()).y, top, "fotka po nakreslení poskočila");
  await inTop(button("Nechat jen výřez"));
  assert.equal(await driver.executeScript("return document.querySelector('.buttons').offsetHeight"), row, "řádek tlačítek se zalomil");

  // nad rámečkem se táhne, za okraj a roh se mění velikost, vedle zůstává lupa
  assert.deepEqual(
    [await cursor(0.5, 0.5), await cursor(0.1, 0.1), await cursor(0.75, 0.75), await cursor(0.75, 0.5), await cursor(0.5, 0.25)],
    ["move", "zoom-in", "nwse-resize", "ew-resize", "ns-resize"],
  );
  // klepnutí se škubnutím rámeček neposune ani nezvětší fotku
  const before = await frame();
  await driver.actions().move(at(0.5, 0.5)).press().move({ origin: Origin.POINTER, x: 2, y: 2 }).release().perform();
  assert.deepEqual(await frame(), before);
  assert.equal(await zoomed(), false, "klepnutí do rámečku fotku zvětšilo");
  // za roh a za okraj se rámeček zmenší a za vnitřek posune; fotka se přitom nesmí označit jako text
  const pull = async (sel, x, y) => {
    const grip = await inTop(By.css(sel));
    await driver.actions().move({ origin: grip }).press().move({ origin: grip, x: Math.round(width * x), y: Math.round(height * y) }).release().perform();
  };
  await pull(".grip.rb", -0.1, -0.1);
  assert.ok(near(await frame(), [25, 25, 40, 40]), `zmenšený rámeček ${await frame()}`);
  await pull(".grip.r", 0.1, 0.1);
  assert.ok(near(await frame(), [25, 25, 50, 40]), `rozšířený rámeček ${await frame()}`);
  await pull(".grip.r", -0.1, 0);
  await driver.actions().move(at(0.45, 0.45)).press().move(at(0.5, 0.5)).move(at(0.55, 0.55)).release().perform();
  assert.ok(near(await frame(), [35, 35, 40, 40]), `posunutý rámeček ${await frame()}`);
  assert.equal(await zoomed(), false, "tažení rámečku fotku zvětšilo");
  assert.equal(await driver.executeScript("return getComputedStyle(arguments[0]).webkitUserSelect", photo), "none", "fotka jde označit jako text");
  assert.equal(await driver.executeScript("return getSelection().type === 'Range'"), false, "tažením se něco označilo");
  await driver.actions().move(at(0.1, 0.1)).click().perform();
  await driver.wait(zoomed, 5000, "klepnutí vedle rámečku fotku nezvětšilo");
  // zvětšená se klepnutím zavře, okno zápisu zůstane
  await driver.sleep(500);
  const big = await el(By.css(".stage img"));
  await driver.actions().move({ origin: big }).click().perform();
  await driver.wait(async () => !(await zoomed()), 5000, "zvětšená fotka se klepnutím nezavřela");
  assert.equal(await photo.isDisplayed(), true);

  // Označit znovu: dosavadní rámeček platí, dokud není nový nakreslený; Escape ho nechá a okno nezavře
  const old = await frame();
  await press("▭ Označit znovu");
  await clear("Táhněte myší přes zápis");
  assert.equal(await cursor(0.5, 0.5), "crosshair");
  await driver.actions().move(at(0.05, 0.05)).press().move(at(0.1, 0.1)).move(at(0.2, 0.2)).perform();
  assert.deepEqual(await frame(), old, "dosavadní rámeček zmizel dřív, než je nový hotový");
  await escape();
  await driver.actions().release().perform();
  assert.deepEqual(await frame(), old, "Escape dosavadní rámeček nenechal");
  assert.equal(await cursor(0.55, 0.55), "move");
  await press("▭ Označit znovu");
  await drawFrame();
  assert.ok(near(await frame(), [25, 25, 50, 50]), `nový rámeček ${await frame()}`);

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
  await press("Zrušit rámeček");
  await press("▭ Označit zápis");
  await drawFrame();

  await newBook(BOOK);
  await (await field("Strana")).sendKeys("fol. 12");
  // údaj, u kterého se okno otevřelo, je zaškrtnutý; k tomu narození otce
  assert.equal(await (await fact("Narození 1900")).isSelected(), true);
  await inTop(containing("Otec Josef Testovací"));
  assert.deepEqual(await stars(), [], "u jediného údaje není co volit");
  await (await fact("Narození 1950")).click();
  // hvězdičky se vykreslí až po zpracování kliknutí, na pomalém stroji o chvíli později
  await driver.wait(async () => (await stars()).length, 5000).catch(() => {});
  assert.deepEqual(await stars(), ["★ Narození 1900", "☆ Narození 1950"]);
  await saveRecord();
  await waitRows((r) => r.length === 1 && r[0][0] === BOOK && r[0][1].includes("i u dalších osob (1)") && r[0][2], "řádek zápisu nesedí");

  // rámeček i zaškrtnutí zůstaly
  await openRow(0);
  await waitPhotos(1);
  assert.ok(near(await frame(), [25, 25, 50, 50]), `uložený rámeček ${await frame()}`);
  await driver.wait(async () => (await fact("Narození 1950")).isSelected(), 5000, "narození otce není zaškrtnuté");

  // hlavní událost jde změnit i na údaj jiné osoby
  assert.deepEqual(await stars(), ["★ Narození 1900", "☆ Narození 1950"]);
  await (await inTop(By.css(".star:not(.on)"))).click();
  assert.deepEqual(await stars(), ["☆ Narození 1900", "★ Narození 1950"]);
  await saveRecord();
  await openRow(0);
  await driver.wait(async () => (await stars()).join() === "☆ Narození 1900,★ Narození 1950", 5000, "volba hlavní události se neuložila");
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
});

test("fotka vložená u události otevře okno zápisu a dokument nepotřebuje knihu", async () => {
  await pasteImage(await el(By.css(".records .paste")));
  await waitPhotos(1);
  // druhá fotka přes Ctrl+V, i když je kurzor v názvu nové knihy; název se nezmění
  await pickSource("+ Nová kniha");
  const title = await inTop(By.css("input.title"));
  const before = await title.getAttribute("value");
  await pasteImage(title);
  await waitPhotos(2);
  await inTop(containing("Fotka 2 / 2, klepnutím na náhled přepnete."));
  assert.equal(await title.getAttribute("value"), before);
  // obrázek zkopírovaný na webu má u sebe adresu, do políčka se přesto nevloží jako text
  await pasteImage(title, "https://archiv.example/snimek/12");
  await waitPhotos(3);
  assert.equal(await title.getAttribute("value"), before);
  await (await inTop(By.css(".pages button:nth-of-type(2)"))).click();
  await inTop(containing("Fotka 2 / 3"));
  await press("Odebrat fotku");
  await waitPhotos(2);
  await press("Odebrat fotku");
  await waitPhotos(1);
  await pickSource("Dokument");
  await press("Rodný list");
  await (await field("Kde je uložený")).sendKeys("doma");
  await inTop(containing("Uloží se jako „Rodný list, Jan Testovací 1900“."));
  await saveRecord();
  await waitRows((r) => r.length === 2 && r[1][0] === "Rodný list, Jan Testovací 1900" && r[1][2], "dokument nesedí");
});

test("vyplněný přepis se po přidání fotky nesbalí a psaní pokračuje na stejném místě", async () => {
  await addRecord();
  const text = await inTop(By.css("textarea"));
  await text.sendKeys("Ves Lhota.");
  await driver.executeScript("arguments[0].setSelectionRange(3, 3)", text);
  await pasteImage(text);
  await waitPhotos(1);
  await driver.actions().sendKeys("nice").perform();
  assert.equal(await (await inTop(By.css("textarea"))).getAttribute("value"), "Vesnice Lhota.");
  // druhá fotka také nic nesbalí; smazaný text nechá políčko otevřené, dokud se do něj píše
  await pasteImage(text);
  await waitPhotos(2);
  assert.equal(await text.isDisplayed(), true);
  await text.clear();
  assert.equal(await (await inTop(By.css("textarea"))).isDisplayed(), true);
  // sbalené Další údaje knihy ukážou, že v nich něco je
  await pickSource("+ Nová kniha");
  await press("▸ Další údaje");
  await (await field("Poznámka")).sendKeys("inv. č. 5");
  await press("▾ Další údaje");
  await inTop(button("▸ Další údaje (1)"));
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
});

test("text ze schránky se vloží do prázdného přepisu, k vyplněnému se jen nabídne připojit", async () => {
  await addRecord();
  await pasteImage(await inTop(By.css("textarea")));
  await waitPhotos(1);
  await inTop(button("+ Přepis nebo poznámka"));
  // soubor, který není obrázek, má u sebe svůj název jako text a do přepisu nepatří
  await pasteOutside("smlouva.pdf", "smlouva.pdf");
  await inTop(containing("Ve schránce není obrázek"));
  await inTop(button("+ Přepis nebo poznámka"));
  await pasteOutside("Dne 14. února\nAntonín, syn Josefa");
  const text = await inTop(By.css("textarea"));
  assert.equal(await text.getAttribute("value"), "Dne 14. února\nAntonín, syn Josefa");
  assert.equal((await driver.findElements(containing("Ve schránce není obrázek"))).length, 0);
  await pasteOutside("Svědek Jan");
  await inTop(containing("Ve schránce je text, ne obrázek."));
  assert.equal(await text.getAttribute("value"), "Dne 14. února\nAntonín, syn Josefa");
  await press("Připojit k přepisu");
  assert.equal(await text.getAttribute("value"), "Dne 14. února\nAntonín, syn Josefa\nSvědek Jan");
  assert.equal((await driver.findElements(containing("Ve schránce je text"))).length, 0);
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));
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
