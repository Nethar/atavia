// Pokrytí předků ve vějíři: barvy políček, pruhy po generacích, bublina prázdného místa
// a přehled Co mi chybí jen s jednou generací. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, clickSvg, containing, driver, el, gone, menu, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-coverage-"));
const ged = path.join(dir, "pokryti.ged");
const saved = path.join(dir, "Pokryti.atavia");
const person = (id, name, sex, ...rest) => [`0 @I${id}@ INDI`, `1 NAME ${name}`, `1 SEX ${sex}`, ...rest];
const family = (id, husb, wife, child) => [`0 @F${id}@ FAM`, ...(husb ? [`1 HUSB @I${husb}@`] : []), ...(wife ? [`1 WIFE @I${wife}@`] : []), `1 CHIL @I${child}@`];
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    ...person(1, "Petr /Dvořák/", "M", "1 BIRT", "2 DATE 1940", "2 SOUR @S1@", "1 FAMC @F1@"),
    ...person(2, "Jaroslav /Dvořák/", "M", "1 FAMS @F1@", "1 FAMC @F2@"),
    ...person(3, "Věra /Horáková/", "F", "1 FAMS @F1@", "1 FAMC @F3@"),
    ...person(4, "Jindřich /Dvořák/", "M", "1 FAMS @F2@", "1 FAMC @F4@"),
    ...person(5, "Marie /Šimková/", "F", "1 FAMS @F2@"),
    // nemanželská: otec je zapsaný jako neznámý
    ...person(6, "Růžena /Horáková/", "F", "1 FAMS @F3@", "1 _FATHER_UNKNOWN Y"),
    ...person(7, "Antonín /Horák/", "M", "1 FAMS @F3@"),
    ...person(8, "Josef /Dvořák/", "M", "1 FAMS @F4@"),
    ...family(1, 2, 3, 1), ...family(2, 4, 5, 2), ...family(3, 7, 6, 3), ...family(4, 8, null, 4),
    "0 @S1@ SOUR", "1 TITL Matrika Zkušebnice",
    "0 TRLR",
  ].join("\n") + "\n",
);

after(async () => {
  await driver?.executeScript("for (const k of ['openLastOnStart', 'recentFiles', 'fanLook', 'treeLook']) localStorage.removeItem(k);").catch(() => {});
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
const row = async (g) => (await (await el(By.css(`[data-generation="${g}"]`))).getText()).replace(/\s+/g, " ");
const cell = (n) => By.css(`svg g.segment[data-number="${n}"]`);

test("vějíř s pokrytím z nabídky Kontrola", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Pokryti' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.), "Dvořák Petr")]`));
  await el(containing("Petr Dvořák", "h1"));
  await menu("Kontrola", "Pokrytí předků");
  await el(cell(2));
  assert.equal(await row(1), "Rodiče 100 % 2 z 2 hotovo");
  assert.equal(await row(2), "Prarodiče 100 % 4 z 4 hotovo");
  // Růžena má otce neznámého: možných je 7 míst z 8, chybí 6 rodičů
  assert.equal(await row(3), "Praprarodiče 14 % 1 z 7 zbývá 6");
  assert.equal(await row(4), "4. generace 0 % 0 z 14 zbývá 2");
  assert.match(await (await el(By.css("[data-coverage=people]"))).getText(), /^7\s+známých předků\s+doložených pramenem: 2$/);
  assert.match(await (await el(By.css("[data-coverage=total]"))).getText(), /^54\s%\s+míst do 3\. generace\s+7 z 13 možných$/);
  // samy se ukážou známé generace a jedna navíc; místo nad neznámým otcem je jedna šrafovaná plocha
  await el(cell(16));
  assert.equal((await driver.findElements(cell(32))).length, 0);
  for (const n of [14, 28]) assert.match(await (await el(cell(n))).findElement(By.css("path")).getAttribute("fill"), /coverage-closed/);
  assert.equal((await driver.findElements(cell(29))).length, 0);
});

test("prázdné místo řekne, komu chybí rodič", async () => {
  const tip = By.css("[data-place-tip]");
  await clickSvg(await (await el(cell(9))).findElement(By.css("path")));
  assert.match(await (await el(tip)).getText(), /Neznámá matka, 3\. generace\s+chybí u: Jindřich Dvořák/);
  await clickSvg(await (await el(cell(14))).findElement(By.css("path")));
  assert.match(await (await el(tip)).getText(), /Dál to nejde, 3\. generace\s+otec neznámý u: Růžena Horáková/);
  await clickSvg(await (await el(cell(18))).findElement(By.css("path")));
  assert.match(await (await el(tip)).getText(), /Neznámý předek, 4\. generace\s+nejdřív najděte rodiče u: Jindřich Dvořák/);
});

test("zbývá otevře Co mi chybí jen s tou generací", async () => {
  await click(By.css('[data-generation="4"] button'));
  await el(containing("Jen chybějící předci ve 4. generaci"));
  const items = () => driver.findElements(By.css("[data-panel] ul.items li"));
  await driver.wait(async () => (await items()).length === 1, 5000);
  assert.match(await (await items())[0].getText(), /Josef Dvořák/);
  await click(byText("Ukázat všechny", "button"));
  await driver.wait(async () => (await items()).length === 5, 5000);
  // procenta v přehledu jsou stejná jako ve vějíři
  await el(containing("1 / 7", "td"));
});

test("počítadlo přidá generaci a volba jde vypnout", async () => {
  await click(By.css('.stepper button[aria-label]:last-of-type'));
  await el(cell(32));
  await click(By.css("[data-option=coverage]"));
  await gone(By.css("aside.coverage"));
  // běžný vějíř prázdná místa nekreslí
  await gone(cell(9));
});
