// Záloha do složky: okno z nabídky Tisk a export uloží rodokmen, GEDCOM a tabulky
// (rozmístění fotek a výřezů testuje jádro v crates/atavia-core/tests/folder_export.rs).
import { test } from "node:test";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, byText, click, containing, driver, el, gone, inModal, By, newTreeWithPerson, useApp, menu } from "./helpers.mjs";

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
  await (await inModal(byText("Uložit zálohu", "button"))).click();
  await el(By.css("[data-testid=folder-export-done]"), 30000);
  const names = fs.readdirSync(dir);
  assert.ok(names.some((n) => n.endsWith(".ged")), names.join(", "));
  assert.ok(names.some((n) => n.endsWith(".atavia")), names.join(", "));
  assert.ok(names.includes("osoby.csv"), names.join(", "));
  await el(byText("Otevřít složku", "button"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  fs.rmSync(dir, { recursive: true, force: true });
});
