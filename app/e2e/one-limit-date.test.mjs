// Data „po 1908“ a „před 1908“: rok s hranicí v záhlaví karty, mini stromu, stromu i vějíři
// a věk „nejméně“ ve shrnutí. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, byText, cardMore, click, containing, driver, el, gone, inModal, modal, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-one-limit-"));
const ged = path.join(dir, "hranice.ged");
const saved = path.join(dir, "Hranice.atavia");
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Anna /Zkušební/", "1 SEX F", "1 BIRT", "2 DATE 5 SEP 1867", "1 DEAT", "2 DATE AFT 1908", "1 FAMC @F1@",
    "0 @I2@ INDI", "1 NAME Josef /Zkušební/", "1 SEX M", "1 BIRT", "2 DATE BEF 1840", "1 DEAT", "2 DATE 1901", "1 FAMS @F1@",
    "0 @F1@ FAM", "1 HUSB @I2@", "1 CHIL @I1@",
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

useApp();

const texts = (css) => driver.executeScript("return [...document.querySelectorAll(arguments[0])].map((e) => e.textContent.replaceAll('\\u00a0', ' ').trim())", css);

test("rok s hranicí na kartě, ve shrnutí a ve stromech", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Hranice' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(By.xpath("//button[contains(normalize-space(.), 'Zkušební Anna')]"));
  await el(containing("Anna Zkušební", "h1"));
  assert.deepEqual(await texts("[data-name=years]"), ["(1867 – po 1908)"]);
  await driver.wait(async () => (await texts("[data-mini=parent]")).some((t) => t.includes("* před 1840")), 5000, "rok otce v mini stromu");

  await cardMore("Shrnutí (text)…");
  await modal();
  const summary = await inModal(By.css("textarea"));
  await driver.wait(async () => (await summary.getAttribute("value")).includes("délka života: nejméně 41 let"), 5000, "věk ve shrnutí");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await click(By.css("[data-view=tree]"));
  await ancestorsTree();
  await driver.wait(async () => (await texts("svg g.node text")).includes("* 1867 † po 1908"), 10000, "roky v boxu stromu");
  assert.ok((await texts("svg g.node text")).includes("* před 1840 † 1901"));
  // soubor se zavře, aby ho šlo na Windows smazat
  assert.equal(await invoke("close_tree", {}), null);
});
