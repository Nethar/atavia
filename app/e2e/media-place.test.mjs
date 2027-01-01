// Kde jsou fotky uložené: přesun z rodokmenu do prázdné složky na disku, nalezení přesunuté
// složky a návrat do rodokmenu (rozmístění a kontrolu souborů testuje jádro v tests/media_place.rs).
import { test } from "node:test";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, containing, driver, el, gone, menu, newTreeWithPerson, useApp } from "./helpers.mjs";
import { button, inTop, press } from "./records.mjs";

useApp();

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-place-"));
const target = path.join(dir, "Fotky");
const moved = path.join(dir, "Jinam", "Fotky");
const png = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");
const pickFolder = (p) => driver.executeScript("window.__mediaFolder = arguments[0]", p);
const files = (root) => readdirSync(root, { recursive: true, withFileTypes: true }).filter((e) => e.isFile()).map((e) => e.name).sort();

test("fotky se přesunou do prázdné složky", async () => {
  const names = ["dopis.png", "svatba.png"];
  // různý obsah, aby se soubory nepoznaly jako stejné
  names.forEach((n, i) => writeFileSync(path.join(dir, n), Buffer.concat([png, Buffer.alloc(200_000 * (i + 1), i + 1)])));
  await newTreeWithPerson();
  await menu("Rodokmen", "Fotky a soubory");
  await driver.executeScript("window.__mediaPick = arguments[0]", names.map((n) => path.join(dir, n)));
  await (await inTop(button("Vložit soubory…"))).click();
  await press("Vložit (2)");
  await el(containing("Uvnitř rodokmenu: 2 soubory"));

  await press("⋯ Další");
  await press("Změnit uložení…");
  assert.equal(await (await inTop(button("Vrátit do rodokmenu…"))).isEnabled(), false);
  await press("Přesunout do složky…");
  // složka, ve které něco je, se nepoužije; nabídne se v ní nová
  await pickFolder(dir);
  await press("Vybrat…");
  await el(containing("Tato složka není prázdná."));
  assert.equal(await (await inTop(button("Přesunout do složky"))).isEnabled(), false);
  mkdirSync(target);
  await pickFolder(target);
  await press("Vybrat…");
  await gone(containing("Tato složka není prázdná."));
  if (process.env.SHOT) writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");
  await press("Přesunout do složky");
  await el(containing("Hotovo, do složky přesunuto: 2 soubory."), 30000);
  assert.deepEqual(files(target), names);
  assert.ok(readFileSync(path.join(target, "Ostatní soubory", "dopis.png")).equals(readFileSync(path.join(dir, "dopis.png"))));
  await press("Zavřít");
  await el(containing("Teď tady: 2 soubory"));
  if (process.env.SHOT_PLACES) writeFileSync(process.env.SHOT_PLACES, await driver.takeScreenshot(), "base64");
  await press("Zavřít");
  await el(containing("Uvnitř rodokmenu: 0 souborů, na disku: 2."));
});

test("přesunutou složku stačí ukázat jednou", async () => {
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
  mkdirSync(path.dirname(moved));
  renameSync(target, moved);
  await menu("Rodokmen", "Fotky a soubory");
  await el(containing("Na disku chybí 2 soubory"));
  if (process.env.SHOT_LOST) writeFileSync(process.env.SHOT_LOST, await driver.takeScreenshot(), "base64");
  await pickFolder(moved);
  await press("Najít složku…");
  await el(containing("Nalezeno: 2 soubory."));
  await gone(containing("Na disku chybí 2 soubory"));
});

test("fotky se vrátí do rodokmenu a na disku zůstanou", async () => {
  await press("⋯ Další");
  await press("Změnit uložení…");
  await press("Vrátit do rodokmenu…");
  await el(containing("Do rodokmenu se uloží: 2 soubory"));
  await press("Vrátit do rodokmenu");
  await el(containing("Hotovo, do rodokmenu uloženo: 2 soubory."), 30000);
  await press("Zavřít");
  await press("Zavřít");
  await el(containing("Uvnitř rodokmenu: 2 soubory"));
  assert.equal(files(moved).length, 2);
  assert.ok(existsSync(path.join(dir, "dopis.png")));
});
