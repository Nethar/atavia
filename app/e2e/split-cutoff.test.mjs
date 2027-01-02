// Nový rodokmen z vybraných osob: okno předem ukáže, kdo ve výběru chybí a na kolik částí
// se rozpadne; chybějící jde přidat a přidání vzít zpět. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, containing, driver, el, gone, inModal, useApp } from "./helpers.mjs";
import { openTool } from "./search-data.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-split-"));
const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

after(async () => {
  await driver?.executeScript("for (const k of ['openLastOnStart', 'recentFiles']) localStorage.removeItem(k);").catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 1500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const person = (id, given, surname, sex, birth, death, ...families) => [
  `0 @I${id}@ INDI`, `1 NAME ${given} /${surname}/`, `1 SEX ${sex}`, "1 BIRT", `2 DATE ${birth}`, "1 DEAT", `2 DATE ${death}`, ...families,
];
const marriage = (id, husband, wife, ...children) => [
  `0 @F${id}@ FAM`, `1 HUSB @I${husband}@`, `1 WIFE @I${wife}@`, ...children.map((c) => `1 CHIL @I${c}@`),
];
const gedcom = [
  "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
  ...person(1, "Josef", "Dvořák", "M", 1852, 1921, "1 FAMS @F1@"),
  ...person(2, "Anna", "Benešová", "F", 1856, 1930, "1 FAMS @F1@"),
  ...person(3, "Jindřich", "Dvořák", "M", 1885, 1950, "1 FAMC @F1@", "1 FAMS @F3@"),
  ...person(4, "František", "Dvořák", "M", 1888, 1959, "1 FAMC @F1@"),
  ...person(5, "Marie", "Nováková", "F", 1888, 1961, "1 FAMC @F2@", "1 FAMS @F3@"),
  ...person(6, "Jaroslav", "Dvořák", "M", 1910, 1985, "1 FAMC @F3@", "1 FAMS @F4@"),
  ...person(7, "Karel", "Dvořák", "M", 1919, 1994, "1 FAMC @F3@"),
  ...person(8, "Václav", "Novák", "M", 1860, 1932, "1 FAMS @F2@"),
  ...person(9, "Kateřina", "Malá", "F", 1864, 1940, "1 FAMS @F2@"),
  ...person(10, "Božena", "Svobodová", "F", 1914, 1990, "1 FAMS @F4@"),
  ...person(11, "Petr", "Dvořák", "M", 1940, 2012, "1 FAMC @F4@"),
  ...person(12, "Jiří", "Dvořák", "M", 1947, 2019, "1 FAMC @F4@"),
  ...marriage(1, 1, 2, 3, 4), ...marriage(2, 8, 9, 5), ...marriage(3, 3, 5, 6, 7), ...marriage(4, 6, 10, 11, 12),
  "0 TRLR",
].join("\n");

/** Chybějící osoby v panelu, jak jsou pod sebou. */
const missing = () =>
  driver.executeScript("return [...document.querySelectorAll('[aria-modal] .cutoff .row .who strong')].map((e) => e.textContent.trim()).join(', ')");
async function missingAre(names) {
  await driver.wait(async () => (await missing()) === names, 10000).catch(() => {});
  assert.equal(await missing(), names);
}
const press = async (text) => (await inModal(byText(text, "button"))).click();
const toggle = async (who) => (await inModal(By.xpath(`.//ul[@aria-label='Osoby']//label[contains(., '${who}')]/input`))).click();
const shot = async (name) => {
  if (process.env.SPLIT_SHOTS) writeFileSync(path.join(process.env.SPLIT_SHOTS, `${name}.png`), await driver.takeScreenshot(), "base64");
};

test("okno ukáže chybějící příbuzné a oddělené části", async () => {
  const ged = path.join(dir, "Ukázka.ged");
  const saved = path.join(dir, "Ukázka.atavia");
  writeFileSync(ged, gedcom);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Ukázka' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("12 z 12 osob"));
  await openTool("Nový rodokmen z vybraných osob…");
  await press("Zrušit výběr");
  await inModal(containing("Vyberte osoby a ukáže se tu"));
  await press("Vybrat vše");
  await inModal(containing("Výběr drží pohromadě"));
  await inModal(containing("Nikdo z rodičů, partnerů ani dětí"));

  for (const who of ["Nováková Marie", "Svobodová Božena", "Dvořák František", "Dvořák Jiří"]) await toggle(who);
  await inModal(containing("Výběr se rozpadne na 2 nepropojené části"));
  await missingAre("Nováková Marie, Svobodová Božena, Dvořák František, Dvořák Jiří");
  await inModal(containing("Josef Dvořák a dalších 5 osob", "li"));
  await inModal(containing("Václav Novák a 1 další osoba", "li"));
  await inModal(byText("O matku přijdou: Jaroslav Dvořák, Karel Dvořák", "div"));
  await inModal(byText("O partnerku přijde: Jindřich Dvořák", "div"));
  await shot("1-rozpadne-se");
});

test("chybějící jde přidat, propojit a vzít zpět", async () => {
  await press("Propojit (přidá: Marie Nováková)");
  await inModal(containing("Výběr drží pohromadě"));
  await missingAre("Svobodová Božena, Dvořák František, Dvořák Jiří");
  await (await inModal(By.css('button[aria-label="Přidat do výběru: Božena Svobodová"]'))).click();
  await missingAre("Dvořák František, Dvořák Jiří");
  await inModal(containing("Přidáno: Božena Svobodová."));
  await shot("2-po-pridani");
  await press("Vzít zpět");
  await missingAre("Svobodová Božena, Dvořák František, Dvořák Jiří");

  // zúžení na rodiče přidá jen je; když v něm nikdo nezbude, ukážou se zase všichni
  await press("Rodiče 1");
  await missingAre("Svobodová Božena");
  await press("Přidat všechny (1)");
  await missingAre("Dvořák František, Dvořák Jiří");

  // vytvořit jde i s chybějícími
  await press("Vytvořit nový rodokmen (10)");
  await gone(By.css("[aria-modal]"));
  await el(containing("10 z 10 osob"));
});
