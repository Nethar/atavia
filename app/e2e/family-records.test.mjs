// Svatby a rodiče v okně Statistika: skupiny rekordů, věk na dny i ±1 rok a přechod na kartu.
// Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, containing, driver, el, gone, inModal, menu, modal, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-family-records-"));
const ged = path.join(dir, "rekordy.ged");
const saved = path.join(dir, "Rekordy.atavia");
writeFileSync(
  ged,
  `0 HEAD
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
0 @I1@ INDI
1 NAME Adam /Zkušební/
1 SEX M
1 BIRT
2 DATE 1 JAN 1800
1 DEAT
2 DATE 1 JAN 1860
0 @I2@ INDI
1 NAME Berta /Zkušební/
1 SEX F
1 BIRT
2 DATE 1805
1 DEAT
2 DATE 1 JAN 1870
0 @I3@ INDI
1 NAME Cyril /Zkušební/
1 SEX M
1 BIRT
2 DATE 2 FEB 1830
1 FAMC @F1@
0 @F1@ FAM
1 HUSB @I1@
1 WIFE @I2@
1 CHIL @I3@
1 MARR
2 DATE 1 FEB 1825
0 TRLR
`,
);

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

test("svatby a rodiče: věk na dny, ±1 rok a přechod na kartu", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Rekordy' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Zkušební Adam", "button"), 20000);
  await menu("Přehledy", "Statistika");
  await modal();
  // okno si pamatuje poslední záložku
  await (await inModal(byText("Přehled", "button"))).click();
  await el(byText("Svatby a rodiče", "h3"));
  const row = async (label) => {
    const cells = await (await el(By.xpath(`//tr[th[normalize-space(.)='${label}']]`))).findElements(By.css("td"));
    return (await Promise.all(cells.map((c) => c.getText()))).join(": ").replace(/\s+/g, " ");
  };
  assert.equal(await row("Nejmladší ženich"), "Adam Zkušební: 25 let 1 měsíc (9 162 dní)");
  assert.equal(await row("Nejmladší nevěsta"), "Berta Zkušební: 20 ±1 rok");
  assert.equal(await row("Nejstarší matka"), "Berta Zkušební: 25 ±1 rok");
  await (await inModal(By.xpath(".//tr[th[normalize-space(.)='Nejstarší matka']]//button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Berta Zkušební", "h1"));
  // soubor se zavře, aby ho šlo na Windows smazat
  assert.equal(await invoke("close_tree", {}), null);
});
