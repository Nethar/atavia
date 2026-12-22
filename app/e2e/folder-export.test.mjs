// Záloha do složky: okno z nabídky Tisk a export uloží rodokmen, GEDCOM a tabulky
// (rozmístění fotek a výřezů testuje jádro v crates/atavia-core/tests/folder_export.rs).
import { test } from "node:test";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, byText, click, containing, driver, el, footerButtons, gone, inModal, By, Key, newTreeWithPerson, useApp, menu } from "./helpers.mjs";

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
