// Životopis: poznámka události má v časové ose své řádky a stojí až za místem. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-poznamky-"));
const ged = path.join(dir, "poznamky.ged");
const saved = path.join(dir, "Poznámky.atavia");
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Jan /Zkušební/", "1 BIRT", "2 DATE 1850", "2 PLAC Písek", "2 NOTE první řádek", "3 CONT druhý řádek",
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

test("řádky poznámky v časové ose životopisu", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Poznámky' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(containing("Zkušební Jan", "button"));
  await el(containing("Jan Zkušební", "h1"));
  await click(byText("Životopis", "button"));
  await modal();
  const detail = await inModal(By.css("td.detail"));
  // innerText v buňce tabulky ve WebKitu řádky slučuje, proto text a výška zvlášť
  const [text, rows] = await driver.executeScript(
    "const e = arguments[0]; return [e.textContent, e.offsetHeight / parseFloat(getComputedStyle(e).lineHeight)];",
    detail,
  );
  assert.equal(text, "Písek\nprvní řádek\ndruhý řádek");
  assert.ok(rows >= 3, `řádky nejsou pod sebou (${rows})`);
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
