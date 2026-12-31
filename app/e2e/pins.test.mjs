// Připnuté osoby: oddíl nad seznamem, uložení v rodokmenu, skrytý seznam a hledání funkcí. Syntetická data.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, containing, driver, el, gone, Key, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-pins-"));
const ged = path.join(dir, "pripnute.ged");
const saved = path.join(dir, "Připnuté.atavia");
// dost osob, aby se seznam musel posouvat
const people = Array.from({ length: 60 }, (_, i) => `0 @I${i + 1}@ INDI\n1 NAME Osoba${i + 1} /Zkušební/\n1 SEX M\n`);
writeFileSync(ged, `0 HEAD\n1 SOUR TEST\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n${people.join("")}0 TRLR\n`);

after(async () => {
  await driver?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');").catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );
const js = (code) => driver.executeScript(code);
const inList = (name) => By.css(`ul.people button[data-name='Zkušební ${name}']`);
const inPins = (name) => By.xpath(`//section[@data-pinned]//button[contains(normalize-space(.), 'Zkušební ${name}')]`);
const pinnedNames = () => js("return [...document.querySelectorAll('[data-pinned] .name')].map((n) => n.textContent.trim())");
const PINS = By.css("[data-pinned]");
const BUTTON = By.css("[data-pinned-button]");
const item = (label) => By.xpath(`//div[@role='menu']/button[normalize-space(.)='${label}']`);
async function rightClick(where, label) {
  await driver.actions().contextClick(await el(where)).perform();
  await click(item(label));
}
async function reopen() {
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Připnuté' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("60 z 60 osob"), 20000);
}

test("připnuté osoby jsou nad seznamem v pořadí připnutí a zůstanou po otevření", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await reopen();
  await gone(PINS);
  await rightClick(inList("Osoba3"), "Připnout");
  await el(inPins("Osoba3"));
  await rightClick(inList("Osoba1"), "Připnout");
  await el(inPins("Osoba1"));
  assert.deepEqual(await pinnedNames(), ["Zkušební Osoba3", "Zkušební Osoba1"]);
  // na svém místě v seznamu osoba zůstane
  await el(inList("Osoba3"));

  // posunutý seznam: oddíl zůstane vidět a otevře osobu
  await js("document.querySelector('ul.people').scrollTop = 1e6");
  await click(inPins("Osoba3"));
  await el(containing("Osoba3 Zkušební", "h1"));
  await el(By.css("[data-pinned] button.active"));

  await reopen();
  assert.deepEqual(await pinnedNames(), ["Zkušební Osoba3", "Zkušební Osoba1"]);
});

test("při hledání oddíl ustoupí výsledkům", async () => {
  const search = await el(By.css("input.search"));
  await search.sendKeys("Osoba5");
  await gone(PINS);
  await search.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  await el(PINS);
});

test("skrytý seznam: připnuté osoby jsou pod tlačítkem v levém pruhu", async () => {
  assert.equal((await driver.findElements(BUTTON)).length, 0);
  await click(By.css("[data-list-toggle]"));
  await gone(PINS);
  await click(BUTTON);
  await click(item("Zkušební Osoba1"));
  await el(containing("Osoba1 Zkušební", "h1"));
  await click(By.css("[data-list-toggle]"));
  await el(PINS);
  await gone(BUTTON);
});

test("smazaná osoba z oddílu zmizí a po Zpět se vrátí", async () => {
  await rightClick(inPins("Osoba1"), "Smazat osobu");
  await gone(inPins("Osoba1"));
  await click(By.xpath("//div[contains(@class,'toast')]//button[normalize-space(.)='Zpět']"));
  await el(inPins("Osoba1"));
});

test("odepnutí nabídkou i z pole Najít přes slovo záložky", async () => {
  await rightClick(inPins("Osoba1"), "Odepnout");
  await gone(inPins("Osoba1"));
  await click(inPins("Osoba3"));
  await el(containing("Osoba3 Zkušební", "h1"));
  await driver.actions().keyDown(Key.CONTROL).sendKeys("k").keyUp(Key.CONTROL).perform();
  await (await el(By.css(".jump input"))).sendKeys("zalozky"); // ovladač písmena s háčky občas vynechá
  await click(By.xpath("//button[@role='option'][.//span[normalize-space(.)='Odepnout']]"));
  await gone(PINS);
});
