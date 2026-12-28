// Záloha do složky: okno z nabídky Tisk a export uloží rodokmen, GEDCOM a tabulky
// (rozmístění fotek a výřezů testuje jádro v crates/atavia-core/tests/folder_export.rs).
import { test } from "node:test";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, byText, click, containing, driver, el, footerButtons, gone, inModal, By, Key, newTreeWithPerson, useApp, menu, settled } from "./helpers.mjs";

useApp();

test("záloha do složky z nabídky Tisk a export", async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "atavia-zaloha-"));
  await newTreeWithPerson();
  await menu("Tisk a export", "Záloha do složky…");
  await el(containing("výřezy z matrik ve složce Prameny"));
  // systémové okno výběru složky se v testu ovládat nedá
  await driver.executeScript("window.__folderExportDir = arguments[0]", dir);
  await click(byText("Vybrat…", "button"));
  await el(containing(path.basename(dir)));
  const before = await footerButtons();
  assert.ok(before["Uložit zálohu"].main && !before["Zavřít"].main, JSON.stringify(before));
  // rychlý dvojklik okno nezavře
  await driver.actions().doubleClick(await inModal(byText("Uložit zálohu", "button"))).perform();
  await el(By.css("[data-testid=folder-export-done]"), 30000);
  const names = fs.readdirSync(dir);
  assert.ok(names.some((n) => n.endsWith(".ged")), names.join(", "));
  assert.ok(names.some((n) => n.endsWith(".atavia")), names.join(", "));
  assert.ok(names.includes("osoby.csv"), names.join(", "));
  await el(byText("Otevřít složku", "button"));
  // po uložení je hlavní „Zavřít“ a tlačítka zůstala na svém místě
  const after = await footerButtons();
  assert.ok(after["Zavřít"].main && !after["Uložit zálohu"].main, JSON.stringify(after));
  assert.equal(after["Zavřít"].place, before["Zavřít"].place);
  assert.equal(after["Uložit zálohu"].place, before["Uložit zálohu"].place);
  // jiná složka: hlavní je zase „Uložit zálohu“
  const other = fs.mkdtempSync(path.join(os.tmpdir(), "atavia-zaloha-"));
  await driver.executeScript("window.__folderExportDir = arguments[0]", other);
  await click(byText("Vybrat…", "button"));
  await el(containing(path.basename(other)));
  assert.ok((await footerButtons())["Uložit zálohu"].main);
  // záloha se nepovede (složka mezitím zmizela a na jejím místě je soubor): hlavní zůstane „Uložit zálohu“
  fs.rmSync(other, { recursive: true, force: true });
  fs.writeFileSync(other, "");
  await (await inModal(byText("Uložit zálohu", "button"))).click();
  await el(By.css("[aria-modal] .error-text"));
  assert.ok((await footerButtons())["Uložit zálohu"].main);
  fs.rmSync(other);
  fs.mkdirSync(other);
  await (await inModal(byText("Uložit zálohu", "button"))).click();
  await el(By.css("[data-testid=folder-export-done]"), 30000);
  fs.rmSync(other, { recursive: true, force: true });
  // Enter patří hlavnímu tlačítku
  await driver.wait(async () => (await footerButtons())["Zavřít"]?.focused, 5000, "zaměření není na Zavřít");
  await driver.actions().sendKeys(Key.ENTER).perform();
  await gone(By.css("[aria-modal]"));
  fs.rmSync(dir, { recursive: true, force: true });
});

const again = By.css("[data-feature='folder-export-now']");
/** Stiskne Ctrl+Shift+S. */
const press = () => driver.actions().keyDown(Key.CONTROL).keyDown(Key.SHIFT).sendKeys("s").keyUp(Key.SHIFT).keyUp(Key.CONTROL).perform();
const read = (dir, end) => fs.readFileSync(path.join(dir, fs.readdirSync(dir).find((n) => n.endsWith(end))), "utf8");

test("Ctrl+Shift+S zálohuje rovnou do zapamatované složky", async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "atavia-zkratka-"));
  // úpravy přímo na kartě, ať je kam rozepsat změnu
  await driver.executeScript("localStorage.setItem('cardEditInline', '1')");
  await driver.navigate().refresh();
  // po načtení okna se znovu otevře rodokmen z předchozího testu a nabídky se překreslí;
  // klik na „Nový rodokmen“ by mezitím mohl minout
  await el(containing("Jan Testovací", "h1"));
  await settled();
  await newTreeWithPerson();
  // rodokmen ještě nemá složku: položka je šedá a zkratka nic neudělá
  await press();
  await menu("Tisk a export");
  assert.equal(await (await el(again)).isEnabled(), false);
  assert.match((await (await el(again)).getText()).replace(/\s+/g, " "), /Zálohovat znovu Ctrl\+Shift\+S/);
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0);
  await click(By.css("[data-feature='folder-export']"));
  await driver.executeScript("window.__folderExportDir = arguments[0]", dir);
  await click(byText("Vybrat…", "button"));
  await el(containing(path.basename(dir)));
  await (await inModal(byText("Uložit zálohu", "button"))).click();
  await el(By.css("[data-testid=folder-export-done]"), 30000);
  await driver.wait(async () => (await footerButtons())["Zavřít"]?.focused, 5000);
  await driver.actions().sendKeys(Key.ENTER).perform();
  await gone(By.css("[aria-modal]"));
  await menu("Tisk a export");
  assert.equal(await (await el(again)).isEnabled(), true);
  await driver.actions().sendKeys(Key.ESCAPE).perform();

  // rozepsané jméno na kartě se před zálohou uloží, dvojí stisk spustí jen jednu zálohu
  await driver.executeScript(`
    window.__toasts = [];
    new MutationObserver(() => {
      const text = document.querySelector(".toast")?.textContent.trim() ?? "";
      if (text !== window.__toasts.at(-1)) window.__toasts.push(text);
    }).observe(document.body, { childList: true, subtree: true, characterData: true });
  `);
  const given = await el(By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']"));
  await given.sendKeys(Key.END, " Rozepsaný");
  // dva stisky hned po sobě v jednom kroku: mezi dvěma kroky testu by malá záloha stihla doběhnout
  await driver.executeScript(`
    const key = () => (document.activeElement ?? document.body).dispatchEvent(
      new KeyboardEvent("keydown", { key: "S", code: "KeyS", ctrlKey: true, shiftKey: true, bubbles: true, cancelable: true }));
    key();
    key();
  `);
  await el(containing("nově zapsané soubory", "div[@role='status']"), 30000);
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0);
  assert.ok(read(dir, ".ged").includes("Rozepsaný"), "rozepsaná změna v záloze chybí");
  await driver.sleep(1500);
  const toasts = await driver.executeScript("return window.__toasts");
  assert.equal(toasts.filter((t) => t.includes("nově zapsané soubory")).length, 1, JSON.stringify(toasts));

  // složka zmizela (odpojený disk): nezaloží se znovu, otevře se okno s vysvětlením
  fs.rmSync(dir, { recursive: true, force: true });
  await press();
  await el(containing("není dostupná", "p"));
  assert.ok(!fs.existsSync(dir));
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
});
