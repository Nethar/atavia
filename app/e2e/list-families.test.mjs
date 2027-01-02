// Rejstřík rodin v seznamu osob: větší rodokmen začíná sbalenými rodinami, klepnutí a tlačítko je rozbalí,
// hledání ukáže osoby hned. K tomu filtr „naposledy upravené“. Syntetická data.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, containing, driver, el, gone, Key, modal, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-families-"));
const ged = path.join(dir, "rodiny.ged");
const saved = path.join(dir, "Rodiny.atavia");
// šest rodin po deseti osobách
const NAMES = ["Adam", "Beran", "Cibulka", "Dub", "Erban", "Fiala"];
const people = NAMES.flatMap((surname, f) => Array.from({ length: 10 }, (_, i) => `0 @I${f * 10 + i + 1}@ INDI\n1 NAME Osoba${i} /${surname}/\n1 SEX M\n`));
writeFileSync(ged, `0 HEAD\n1 SOUR TEST\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n${people.join("")}0 TRLR\n`);

const CLEAR = ["openLastOnStart", "recentFiles", "listFamilies"].map((k) => `localStorage.removeItem('${k}');`).join(" ");
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp({ inlineCard: true });

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );
const js = (code, ...args) => driver.executeScript(code, ...args);
const family = (name) => By.xpath(`//button[@data-family][span[1][normalize-space(.)='${name}']]`);
const families = () => js("return [...document.querySelectorAll('ul.people .family')].map((b) => [...b.querySelectorAll('span')].map((s) => s.textContent.trim()).join(' '))");
const open = () => js("return [...document.querySelectorAll('ul.people .family[aria-expanded=true] span:first-child')].map((s) => s.textContent.trim())");
const shown = () => js("return document.querySelectorAll('ul.people button[data-id]').length");
const active = () => js("return document.querySelector('ul.people button.active')?.dataset.name ?? null");
const until = (what, value) =>
  driver.wait(async () => JSON.stringify(await what()) === JSON.stringify(value), 5000).catch(async () => assert.deepEqual(await what(), value));
const FOLD = By.css("button.fold");
const inList = (name) => By.css(`ul.people button[data-name='${name}']`);

async function reopen() {
  await js(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Rodiny' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("60 z 60 osob"), 20000);
}

test("větší rodokmen začíná seznamem rodin, klepnutí rodinu rozbalí a sbalí", async () => {
  await js(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await reopen();
  assert.deepEqual(await families(), NAMES.map((n) => `${n} 10`));
  await until(shown, (await open()).length * 10);

  await click(family("Cibulka"));
  await click(inList("Cibulka Osoba3"));
  await until(active, "Cibulka Osoba3");
  await until(open, ["Cibulka"]);
  await until(shown, 10);

  // rodina vybrané osoby jde také sbalit
  await click(family("Cibulka"));
  await until(shown, 0);
});

test("šipky projdou i sbalené rodiny a rodina vybrané osoby se rozbalí", async () => {
  await click(family("Cibulka"));
  await click(inList("Cibulka Osoba9"));
  await driver.actions().sendKeys(Key.ARROW_DOWN).perform();
  await until(active, "Dub Osoba0");
  // Cibulka zůstane, rozbalil ji uživatel; Dub se po odchodu zase sbalí
  await until(open, ["Cibulka", "Dub"]);
  await driver.actions().sendKeys(Key.ARROW_UP).perform();
  await until(active, "Cibulka Osoba9");
  await until(open, ["Cibulka"]);
});

test("hledání ukáže osoby hned, po něm jsou zase rodiny", async () => {
  const field = await el(By.css(".list-head input.search"));
  await field.sendKeys("osoba7");
  await until(shown, 6);
  await gone(FOLD);
  await field.sendKeys(Key.ESCAPE);
  await js("const f = document.querySelector('.list-head input.search'); f.value = ''; f.dispatchEvent(new Event('input', { bubbles: true }));");
  await until(open, ["Cibulka"]);
});

test("tlačítko rozbalí a sbalí vše a program si to pamatuje", async () => {
  assert.equal(await (await el(FOLD)).getText(), "Rozbalit vše");
  await click(FOLD);
  await until(open, NAMES);
  await until(shown, 60);
  await reopen();
  await until(shown, 60);
  await click(FOLD);
  await until(async () => (await open()).length <= 1, true);
});

test("naposledy upravené: nejnovější nahoře, bez rodin", async () => {
  const show = (value) =>
    js("const s = document.querySelector('select.filter'); s.value = arguments[0]; s.dispatchEvent(new Event('change', { bubbles: true }));", value);
  await show("recent");
  await el(containing("Zatím tu nejsou žádné úpravy"));
  await show("");
  for (const name of ["Erban Osoba4", "Adam Osoba6"]) {
    const [surname, given] = name.split(" ");
    if (!(await open()).includes(surname)) await click(family(surname));
    await click(inList(name));
    await el(containing(`${given} ${surname}`, "h1"));
    await (await el(By.css(".card-editor input.surname"))).sendKeys("ek", Key.TAB);
    await el(containing(`${given} ${surname}ek`, "h1"));
  }
  await show("recent");
  const names = () => js("return [...document.querySelectorAll('ul.people button[data-id]')].map((b) => b.dataset.name)");
  await until(names, ["Adamek Osoba6", "Erbanek Osoba4"]);
  await gone(FOLD);
  assert.deepEqual(await families(), []);
  await show("");
  await el(FOLD);
});

test("odkaz v nabídce otevře Nastavení na jménech žen", async () => {
  await click(By.css(".sort-button"));
  await click(By.xpath("//div[contains(@class,'list-menu')]//button[contains(.,'Jména žen')]"));
  await modal();
  await driver.wait(
    () => js("const e = document.querySelector('[aria-modal] [data-name-mode]'), r = e?.getBoundingClientRect(); return !!r && r.height > 0 && r.top > 0 && r.bottom < innerHeight;"),
    5000,
    "volba jmen žen není vidět",
  );
  await gone(By.css(".list-menu"));
});
