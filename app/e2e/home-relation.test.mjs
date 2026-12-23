// Vztah k domovské osobě v pruhu s cestou: vzdálený předek má číslo generace místo řady
// „pra“ a klik na vztah otevře Příbuzní a vztahy s celou cestou. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, containing, driver, el, inModal, modal, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-relation-"));
const ged = path.join(dir, "linie.ged");
const saved = path.join(dir, "Linie.atavia");

// osm generací otců: Muž1 (domovská osoba) až Muž8
const COUNT = 8;
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (let i = 1; i <= COUNT; i++) {
  lines.push(`0 @I${i}@ INDI`, `1 NAME Muž${i} /Dlouhý/`, "1 SEX M");
  if (i < COUNT) lines.push(`1 FAMC @F${i}@`);
  if (i > 1) lines.push(`1 FAMS @F${i - 1}@`);
}
for (let i = 1; i < COUNT; i++) lines.push(`0 @F${i}@ FAM`, `1 HUSB @I${i + 1}@`, `1 CHIL @I${i}@`);
writeFileSync(ged, [...lines, "0 TRLR"].join("\n") + "\n");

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
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );
// volba ID v seznamu osob
const setIds = (on) =>
  driver.executeScript(
    "const l = JSON.parse(localStorage.getItem('list') ?? '{}'); l.showId = arguments[0]; localStorage.setItem('list', JSON.stringify(l));",
    on,
  );
const listItem = (name) => By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.), ${JSON.stringify(name)})]`);
const relation = By.css("[data-path-bar] [data-home-relation]");

test("vztah k domovské osobě je čitelný a otevře celou cestu", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Linie' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await setIds(false);
  await driver.navigate().refresh();
  await driver.actions().contextClick(await el(listItem("Dlouhý Muž1"), 20000)).perform();
  await click(By.xpath("//div[@role='menu']/button[normalize-space(.)='Nastavit jako domovskou osobu']"));
  await el(containing("Domovská osoba: Dlouhý Muž1"));

  await click(listItem("Dlouhý Muž8"));
  await el(containing("Muž8 Dlouhý", "h1"));
  assert.equal(await (await el(relation)).getText(), "předek v 7. generaci z otcovy strany");

  await click(relation);
  await modal();
  // záložka Vztah k jiné osobě s vybranou domovskou osobou a celou cestou
  const on = await inModal(By.css(".tabs button.on"));
  assert.equal(await on.getText(), "Vztah k jiné osobě");
  await inModal(By.xpath(".//p[contains(@class,'big')][contains(., 'potomek v 7. generaci')]"));
  const steps = await driver.findElements(By.css("[aria-modal] ol.path li"));
  assert.equal(steps.length, COUNT);
  // konec cesty může být odrolovaný, proto text z DOM
  assert.match(await steps[COUNT - 1].getAttribute("textContent"), /Muž1/);
  // ID se bez volby v seznamu osob neukazuje
  assert.doesNotMatch(await steps[COUNT - 1].getAttribute("textContent"), /ID/);
  await driver.executeScript("document.querySelector('[aria-modal] footer button:last-child')?.click()");
});

test("ID zapnuté v seznamu osob je i ve výběru osoby a v cestě", async () => {
  await setIds(true);
  try {
    await click(relation);
    await modal();
    await inModal(By.css("ol.path li"));
    const steps = await driver.findElements(By.css("[aria-modal] ol.path li"));
    assert.equal(steps.length, COUNT);
    for (const s of steps) assert.match(await s.getAttribute("textContent"), /ID \S+/);
    const picked = await inModal(By.css(".pick li button.active"));
    assert.match(await picked.getAttribute("textContent"), /Muž1\s+ID \S+/);
    await driver.executeScript("document.querySelector('[aria-modal] footer button:last-child')?.click()");
  } finally {
    await setIds(false);
  }
});
