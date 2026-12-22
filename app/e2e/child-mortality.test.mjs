// Dětská úmrtnost v okně Statistika: počty s procenty, rozbalení seznamu a přechod
// na kartu dítěte. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, containing, driver, el, gone, inModal, menu, modal, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-mortality-"));
const ged = path.join(dir, "umrtnost.ged");
const saved = path.join(dir, "Úmrtnost.atavia");
const people = [
  ["Anežka", "5 MAR 1850", "10 JUN 1850"],
  ["Bedřich", "1 JAN 1852", "2 FEB 1856"],
  ["Cyril", "1 JAN 1820", "1 JAN 1890"],
  // bez přesného data se nepočítá
  ["Dorota", "1855", "1855"],
];
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
people.forEach(([given, born, died], i) => {
  lines.push(`0 @I${i + 1}@ INDI`, `1 NAME ${given} /Zkušební/`, "1 BIRT", `2 DATE ${born}`, "1 DEAT", `2 DATE ${died}`);
});
writeFileSync(ged, [...lines, "0 TRLR", ""].join("\n"));

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

after(async () => {
  await driver
    ?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');")
    .catch(() => {});
  // Windows nedovolí smazat soubor, který má program otevřený
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

test("dětská úmrtnost: počty, seznam a přechod na kartu", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Úmrtnost' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Zkušební Anežka", "button"), 20000);
  await menu("Přehledy", "Statistika");
  await modal();
  // okno si pamatuje poslední záložku
  await (await inModal(byText("Přehled", "button"))).click();
  await el(byText("Dětská úmrtnost", "h3"));
  await el(containing("Procento z 3 osob s přesným datem narození i úmrtí."));
  await el(byText("Zemřelí od 1 do 10 let: 1 (33,3 %)", "summary"));
  await (await inModal(byText("Zemřelí do 1 roku: 1 (33,3 %)", "summary"))).click();
  await el(containing("(1850, 3 měsíce a 5 dní)", "li"));
  await (await inModal(By.xpath(".//li/button[normalize-space(.)='Anežka Zkušební']"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Anežka Zkušební", "h1"));
  // soubor se zavře, aby ho šlo na Windows smazat
  assert.equal(await invoke("close_tree", {}), null);
});
