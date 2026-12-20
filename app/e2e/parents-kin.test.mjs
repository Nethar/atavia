// Řádek „Rodiče jsou příbuzní“ na kartě osoby, jejíž rodiče jsou bratranec
// a sestřenice, a cesta mezi nimi v okně Příbuzní a vztahy. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, containing, driver, el, gone, inModal, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-parents-kin-"));
const ged = path.join(dir, "bratranci.ged");
const saved = path.join(dir, "Bratranci.atavia");

writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Václav /Kmenový/", "1 SEX M", "1 BIRT", "2 DATE 1850", "1 FAMS @F1@",
    "0 @I2@ INDI", "1 NAME Rozálie /Kmenová/", "1 SEX F", "1 BIRT", "2 DATE 1852", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Josef /Kmenový/", "1 SEX M", "1 FAMC @F1@", "1 FAMS @F2@",
    "0 @I4@ INDI", "1 NAME Marie /Kmenová/", "1 SEX F", "1 FAMC @F1@", "1 FAMS @F3@",
    "0 @I5@ INDI", "1 NAME Anna /Jiná/", "1 SEX F", "1 FAMS @F2@",
    "0 @I6@ INDI", "1 NAME Karel /Cizí/", "1 SEX M", "1 FAMS @F3@",
    "0 @I7@ INDI", "1 NAME Tomáš /Kmenový/", "1 SEX M", "1 FAMC @F2@", "1 FAMS @F4@",
    "0 @I8@ INDI", "1 NAME Ludmila /Cizí/", "1 SEX F", "1 FAMC @F3@", "1 FAMS @F4@",
    "0 @I9@ INDI", "1 NAME Pavel /Kmenový/", "1 SEX M", "1 FAMC @F4@",
    "0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 CHIL @I3@", "1 CHIL @I4@",
    "0 @F2@ FAM", "1 HUSB @I3@", "1 WIFE @I5@", "1 CHIL @I7@",
    "0 @F3@ FAM", "1 HUSB @I6@", "1 WIFE @I4@", "1 CHIL @I8@",
    "0 @F4@ FAM", "1 HUSB @I7@", "1 WIFE @I8@", "1 CHIL @I9@",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');";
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

useApp();

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

const listItem = (name) => By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.), ${JSON.stringify(name)})]`);
const line = By.css("button.parents-kin");

test("rodiče bratranec a sestřenice: řádek na kartě a cesta mezi nimi", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {} }), null);
  assert.equal(await invoke("save_tree_as", { path: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Bratranci' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(listItem("Kmenový Pavel"), 20000);

  await click(listItem("Kmenový Pavel"));
  await el(containing("Pavel Kmenový", "h1"));
  const text = await (await el(line)).getText();
  assert.match(text, /^Rodiče jsou příbuzní: bratranec a sestřenice, společní předci /);
  assert.match(text, /Václav Kmenový \(1850\)/);
  assert.match(text, /Rozálie Kmenová \(1852\)/);
  assert.doesNotMatch(text, /a další/);

  // klik ukáže vztah otce a matky s cestou přes společné předky
  await click(line);
  await el(By.css("[aria-modal]"));
  await inModal(containing("sestřenice", "strong"));
  await inModal(containing("Václav Kmenový", "button"));
  await (await inModal(By.xpath(".//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));

  // rodiče, kteří si příbuzní nejsou: řádek není
  await click(listItem("Kmenový Tomáš"));
  await el(containing("Tomáš Kmenový", "h1"));
  await el(containing("Anna Jiná", "button"));
  assert.equal((await driver.findElements(line)).length, 0);
});
