// Pomůcky pro testy okna „Zápis z pramene“: nejvyšší okno, výběr pramene, vložení fotky
// a řádky zápisů u údajů. Jen syntetická data.
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { crc32, deflateSync } from "node:zlib";
import { assert, By, click, driver, el, gone, settled } from "./helpers.mjs";

/** Nejmenší platný obrázek PNG 1×1. */
export const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
);
/** Šedý obrázek PNG dané velikosti: do obrázku 1×1 by rámeček nešel nakreslit. */
export function grayPng(width, height) {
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

/** Složka pro obrázky testu; různé názvy mají různý obsah (bajty za koncem PNG), stejný
 *  obsah by se vložil jen jednou. */
export function imageFolder(name) {
  const dir = mkdtempSync(path.join(os.tmpdir(), `atavia-e2e-${name}-`));
  return (file, extra = file) => {
    const p = path.join(dir, file);
    writeFileSync(p, Buffer.concat([PNG, Buffer.from(extra)]));
    return p;
  };
}

const windows = () => driver.findElements(By.css("[aria-modal]"));
/** Prvek v nejvyšším okně. */
export const inTop = (locator, timeout = 10000) =>
  driver.wait(async () => {
    try {
      return (await (await windows()).at(-1)?.findElement(locator)) ?? false;
    } catch (e) {
      if (/NoSuchElement|StaleElement/.test(e.name)) return false;
      throw e;
    }
  }, timeout, `v okně chybí ${locator}`);
export const button = (text) => By.xpath(`.//button[normalize-space(.)=${JSON.stringify(text)}]`);
/** Klepne na tlačítko, až bude dostupné (Uložit čeká, než se vloží fotky). */
export async function press(text) {
  await driver.wait(async () => (await inTop(button(text))).isEnabled(), 10000, `tlačítko ${text} zůstalo nedostupné`);
  await (await inTop(button(text))).click();
}
/** Čeká, až se zavře nejvyšší z `n` oken. */
export const windowsLeft = (n) => driver.wait(async () => (await windows()).length === n, 10000, `má zůstat oken: ${n}`);
/** Políčko podle začátku popisku. */
export const field = (label) =>
  inTop(By.xpath(`.//label[starts-with(normalize-space(.), ${JSON.stringify(label)})]//*[self::input or self::textarea]`));
/** Zaškrtávací políčko v „Zápis dokládá“. */
export const fact = (text) =>
  inTop(By.xpath(`.//fieldset//label[contains(normalize-space(.), ${JSON.stringify(text)})]/input[@type='checkbox']`));

const editor = "//div[contains(@class,'card-editor')]";
/** Rozbalí nebo sbalí událost upravovanou na kartě. */
export async function openEvent(name) {
  // upozornění ke kartě se dopočítají až chvíli po otevření osoby a obsah posunou; klik by minul
  await settled();
  await click(By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)=${JSON.stringify(name)}]]`));
}
/** „+ Pramen“ u první otevřené události na kartě. Než se událost rozbalí, je na kartě jen
 *  tlačítko u pramenů osoby obecně, proto se hledá jen uvnitř události. */
export async function addRecord() {
  const inEvent = "ancestor::div[contains(@class,'indent') or contains(@class,'second')]";
  // stejně jako v openEvent
  await settled();
  await click(By.xpath(`(${editor}//button[normalize-space(.)='+ Pramen'][${inEvent}])[1]`));
  await inTop(By.css("[data-source-picker]"));
}

/** Text vybraného pramene ve výběru. */
export const chosenSource = async () => (await inTop(By.css("[data-source-picker]"))).getAttribute("value");
/** Napíše do výběru pramene a klepne na nabídnutou položku. */
export async function pickSource(option, text = "") {
  const input = await inTop(By.css("[data-source-picker]"));
  await input.click();
  if (text) await input.sendKeys(text);
  await (await el(By.xpath(`//div[@role='listbox']//button[contains(normalize-space(.), ${JSON.stringify(option)})]`))).click();
}
/** Vyplní v otevřeném zápisu novou knihu (založí se při uložení zápisu). */
export async function newBook(title) {
  await pickSource("+ Nová kniha");
  await setTitle(title);
}
/** Přepíše název knihy (i ten předvyplněný). */
export async function setTitle(title) {
  const input = await inTop(By.css("input.title"));
  await input.clear();
  await input.sendKeys(title);
}

/** Vybere soubory (systémové okno se v testu ovládat nedá). */
export async function pickPhotos(...paths) {
  await driver.executeScript("window.__mediaPick = arguments[0]", paths);
  await (await inTop(button("vybrat soubor…"))).click();
}
let pasted = 0;
/** Napodobí vložení obrázku ze schránky do prvku (WebDriver schránku neovládá). */
export const pasteImage = (target, text = "") =>
  driver.executeScript(
    `const bytes = Uint8Array.from([...atob(arguments[1])].map((c) => c.charCodeAt(0)).concat(arguments[2]));
     const dt = new DataTransfer();
     dt.items.add(new File([bytes], "vyrez.png", { type: "image/png" }));
     if (arguments[3]) dt.setData("text/plain", arguments[3]);
     arguments[0].focus();
     arguments[0].dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));`,
    target,
    PNG.toString("base64"),
    ++pasted,
    text,
  );
/** Napodobí Ctrl+V s textem (a případně souborem) mimo textová políčka. */
export const pasteOutside = (text, file = "") =>
  driver.executeScript(
    `const dt = new DataTransfer(); dt.setData("text/plain", arguments[0]);
     if (arguments[1]) dt.items.add(new File(["x"], arguments[1], { type: "application/pdf" }));
     const at = document.querySelector("[data-drop-target=record] input[type=checkbox]"); at.focus();
     at.dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));`,
    text,
    file,
  );
export const photoCount = () =>
  driver.executeScript("return document.querySelectorAll('[data-drop-target=record] .pages button').length || document.querySelectorAll('[data-drop-target=record] .photo').length");
export const waitPhotos = (n) => driver.wait(async () => (await photoCount()) === n, 10000, `v okně mají být fotky: ${n}`);

/** Uloží zápis a počká, až se okno zavře. */
export async function saveRecord() {
  await press("Uložit");
  await gone(By.css("[data-drop-target=record]"));
}

/** Řádky zápisů u rozepsaných údajů: název, podrobnosti a jestli se opravdu načetl náhled fotky. */
export const recordRows = () =>
  driver.executeScript(`return [...document.querySelectorAll('.record .open')].map((r) => [
    r.querySelector('.title').textContent, r.querySelector('.details')?.textContent ?? '', (r.querySelector('img')?.naturalWidth ?? 0) > 0])`);
export async function waitRows(check, message) {
  try {
    await driver.wait(async () => check(await recordRows()), 10000);
  } catch {
    assert.fail(`${message}: ${JSON.stringify(await recordRows())}`);
  }
}
/** Otevře zápis z řádku (pořadí od nuly). */
export async function openRow(n) {
  await (await driver.findElements(By.css(".record .open")))[n].click();
  await inTop(By.css("[data-source-picker]"));
}
