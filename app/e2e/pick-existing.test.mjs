// „Vybrat z rodokmenu“ v zápisu z pramene: fotky a zápisy jsou po lidech, nahoře osoba, u které
// zápis vzniká; lupa, hledání podle jména a jen celé stránky. Jen syntetická data.
import { test } from "node:test";
import { writeFileSync } from "node:fs";
import { assert, By, Key, byText, click, containing, driver, el, gone, useApp } from "./helpers.mjs";
import { addRecord, button, field, grayPng, imageFolder, inTop, newBook, openEvent, pickPhotos, press, saveRecord, waitPhotos, windowsLeft } from "./records.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const file = imageFolder("vyber");
const image = (name, w, h) => {
  const p = file(name);
  writeFileSync(p, grayPng(w, h));
  return p;
};
const BOOK = "Matrika N Třebíč 1890–1910";

/** Co je v okně vidět: [nadpis skupiny, [text položek]]. */
const groups = () =>
  driver.executeScript(`const text = (x, q) => [...x.querySelectorAll(q)].map((e) => e.innerText.trim());
    return [...[...document.querySelectorAll("[aria-modal]")].at(-1).querySelectorAll("section")].map((s) =>
      [text(s, "h3")[0].replace(/\\s+/g, " "), text(s, ".photo, .entry").map((t) => t.replace(/\\s+/g, " "))])`);
async function waitGroups(expected) {
  let last;
  try {
    await driver.wait(async () => JSON.stringify((last = await groups())) === JSON.stringify(expected), 8000);
  } catch {
    assert.deepEqual(last, expected);
  }
}
const open = async (name, heading) => {
  await click(containing(name, "button"));
  await el(containing(heading, "h1"));
};
const search = async (text) => {
  const input = await inTop(By.css("input[type=search]"));
  await input.clear();
  await input.sendKeys(text || " ");
};

test("výběr z rodokmenu je po lidech a nahoře je osoba, u které zápis vzniká", async () => {
  await familyTree();
  await driver.executeScript(`localStorage.setItem("cardEditInline", "1");
    window.dispatchEvent(new StorageEvent("storage", { key: "cardEditInline" }));`);

  // zápis o narození syna: celá stránka a výřez
  await open("Testovací Jan", "Jan Testovací");
  await openEvent("Narození");
  await addRecord();
  await newBook(BOOK);
  await pickPhotos(image("stranka.png", 600, 400));
  await waitPhotos(1);
  await pickPhotos(image("vyrez.png", 600, 60));
  await waitPhotos(2);
  await (await field("Strana")).sendKeys("str. 50");
  await saveRecord();

  // zápis o narození otce: fotka bez knihy
  await open("Testovací Josef", "Josef Testovací");
  await openEvent("Narození");
  await addRecord();
  await pickPhotos(image("otec.png", 300, 400));
  await waitPhotos(1);
  await saveRecord();

  // další zápis otce: jeho fotka je první, synovy pod ní i s knihou, stranou a příbuzenstvím
  await addRecord();
  await press("vybrat z rodokmenu…");
  await (await inTop(By.xpath(".//button[@role='tab'][contains(., 'Fotky (3)')]"))).click();
  const own = ["Josef Testovací (*1950)", ["Výřez z pramene Narození · 1950"]];
  const son = `${BOOK} str. 50 Narození · 1900`;
  await waitGroups([own, ["Jan Testovací (*1900) · syn", [son, son]]]);

  // jen celé stránky
  const whole = await inTop(By.xpath(".//label[contains(., 'jen celé stránky')]/input"));
  await whole.click();
  await waitGroups([own, ["Jan Testovací (*1900) · syn", [son]]]);
  await whole.click();

  // hledá se i podle jména osoby
  await search("jan 1900");
  await waitGroups([["Jan Testovací (*1900) · syn", [son, son]]]);

  // lupa fotku jen zvětší, výběr zůstane otevřený
  await (await inTop(By.css(".lens"))).click();
  await el(By.css(".stage img"));
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css(".stage img"));
  await windowsLeft(2);

  // zápisy jsou seřazené stejně
  await search("");
  await (await inTop(By.xpath(".//button[@role='tab'][contains(., 'Zápisy (2)')]"))).click();
  await waitGroups([["Josef Testovací (*1950)", ["Zápis bez knihy Narození · 1950"]], ["Jan Testovací (*1900) · syn", [`${BOOK}, str. 50 Narození · 1900`]]]);

  // kliknutí na fotku ji vloží do zápisu
  await (await inTop(By.xpath(".//button[@role='tab'][contains(., 'Fotky')]"))).click();
  await (await inTop(By.css(".photo"))).click();
  await windowsLeft(1);
  await waitPhotos(1);
  await (await inTop(button("Zrušit"))).click();
});

test("u svatby jsou nahoře oba partneři i s obyčejnými fotkami z jejich karet", async () => {
  await windowsLeft(0);
  await open("Testovací Jan", "Jan Testovací");
  await click(byText("+ Přidat partnera", "button"));
  await (await inTop(By.css('input[placeholder="Jméno"]'))).sendKeys("Anna");
  await press("Přidat");
  await windowsLeft(0);
  // fotka na kartě každého z partnerů, bez pramene
  const addPhoto = async (name, title, size) => {
    const failed = await driver.executeAsyncScript(
      `const [name, file, done] = arguments, id = Number(document.querySelector("ul.people button[data-name*='" + name + "']").dataset.id);
       window.__TAURI_INTERNALS__.invoke("media_add", { person: id, files: [{ path: file.path, title: file.title, kind: "", year: "", comment: "", link: false }] })
         .then(() => done(null), (e) => done(String(e?.message ?? e)));`,
      name,
      { path: image(`${title}.png`, ...size), title },
    );
    assert.equal(failed, null);
  };
  await addPhoto("Anna", "Foto Anny", [310, 400]);
  await addPhoto("Testovací Jan", "Foto Jana", [320, 400]);

  await click(By.xpath("//section[contains(@class,'partners') or .//h2[contains(., 'Partne')]]//button[normalize-space(.)='upravit']"));
  await press("+ Pramen");
  await press("vybrat z rodokmenu…");
  await (await inTop(By.xpath(".//button[@role='tab'][contains(., 'Fotky (5)')]"))).click();
  const scan = `${BOOK} str. 50 Narození · 1900`;
  await waitGroups([
    ["Jan Testovací (*1900)", ["Foto Jana", scan, scan]],
    ["Anna", ["Foto Anny"]],
    ["Josef Testovací (*1950) · Jan: otec", ["Výřez z pramene Narození · 1950"]],
  ]);
});
