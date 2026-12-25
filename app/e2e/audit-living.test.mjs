// Kontrola rodokmenu: předci bez dat omylem označení jako žijící. Upozornění na kartě
// a v kontrole, hromadné odškrtnutí a návrat tlačítkem Zpět. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, menu, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-living-"));
const ged = path.join(dir, "zijici.ged");
const saved = path.join(dir, "Žijící.atavia");
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Josef /Zkušební/", "1 SEX M", "1 BIRT", "2 DATE 3 MAY 1871", "1 DEAT", "2 DATE 1940", "1 FAMC @F1@",
    "0 @I2@ INDI", "1 NAME Jan /Zkušební/", "1 SEX M", "1 FAMS @F1@", "1 FAMC @F2@",
    "0 @I3@ INDI", "1 NAME Marie /Zkušební/", "1 SEX F", "1 FAMS @F1@",
    "0 @I4@ INDI", "1 NAME Kateřina /Zkušební/", "1 SEX F", "1 FAMS @F2@",
    "0 @F1@ FAM", "1 HUSB @I2@", "1 WIFE @I3@", "1 CHIL @I1@",
    "0 @F2@ FAM", "1 WIFE @I4@", "1 CHIL @I2@",
    "0 TRLR", "",
  ].join("\n"),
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

useApp({ inlineCard: true });

const row = (name) => By.xpath(`//ul[contains(@class,'issues')]//button[contains(., '${name}')]`);

test("předci bez dat označení jako žijící: upozornění, odškrtnutí všem a Zpět", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Žijící' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Zkušební Josef", "button"), 20000);

  await menu("Rodokmen", "Kontrola rodokmenu…");
  await el(containing("3 osoby jsou označené jako žijící, ale podle dat už nejspíš nežijí."));
  await el(containing("Označen jako žijící, ale syn Josef Zkušební se narodil 1871."));
  await el(containing("Označena jako žijící, ale vnuk Josef Zkušební se narodil 1871."));

  await click(row("Kateřina"));
  await el(containing("Kateřina Zkušební", "h1"));
  await el(containing("Asi už nežije: označena jako žijící, ale vnuk Josef Zkušební se narodil 1871.", "li"));
  if (process.env.SHOT) writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");

  await click(containing("Odškrtnout „žijící“ u všech", "button"));
  await el(containing("Odškrtnuto „žijící“ u 3 osob"));
  await el(containing("V rodokmenu se nenašly žádné rozpory."));
  // krok jde vrátit celý najednou
  await click(By.xpath("//*[contains(@class,'toast') or @role='status']//button[normalize-space(.)='Zpět']"));
  await el(row("Kateřina"));
  // oprava na kartě se v seznamu projeví sama, ostatní řádky zůstanou
  const other = await el(row("Marie"));
  await click(row("Kateřina"));
  await el(containing("Kateřina Zkušební", "h1"));
  await click(By.xpath("//label[normalize-space(.)='žijící']//input"));
  await gone(row("Kateřina"));
  await el(containing("2 osoby jsou označené jako žijící, ale podle dat už nejspíš nežijí."));
  assert.ok(await other.isDisplayed());
  await click(byText("Zavřít", "button"));
  await gone(row("Marie"));
  assert.equal(await invoke("close_tree", {}), null);
});
