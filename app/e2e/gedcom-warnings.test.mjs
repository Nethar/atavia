// Upozornění po načtení GEDCOM: příklady nečitelných řádků a chybějících souborů v údajích
// o rodokmenu i v okně přidání do otevřeného rodokmenu.
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { By, byText, click, containing, driver, el, gone, inModal, menu, newTreeWithPerson, settled, useApp } from "./helpers.mjs";

useApp();

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-gedwarn-"));
const ged = path.join(dir, "upozorneni.ged");
const photos = [1, 2, 3, 4, 5, 6, 7].map((i) => `1 OBJE\n2 FILE C:\\Fotky\\svatba_${i}.jpg`);
writeFileSync(
  ged,
  ["0 HEAD", "1 SOUR SKRIPT", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8", "0 @a@ INDI", "1 NAME Alois /Zkušební/", "1 NOTE Text",
    "a pak se odstěhovali do Brna", ...photos, "0 TRLR", ""].join("\r\n"),
);

/** Řádky příkladů, jak je okno ukazuje. */
const examples = async () => {
  await click(By.xpath("//details[.//div[contains(@class, 'example')]]/summary"));
  await el(byText("ř. 9: „a pak se odstěhovali do Brna“", "div"));
  return driver.executeScript("return [...document.querySelectorAll('.example')].map((e) => e.textContent)");
};
const expected = ["ř. 9: „a pak se odstěhovali do Brna“", ...[1, 2, 3, 4, 5].map((i) => `C:\\Fotky\\svatba_${i}.jpg`), "… a 2 další"];

test("přidání do otevřeného rodokmenu", async () => {
  await newTreeWithPerson();
  await driver.executeScript("window.__mergePick = arguments[0]", ged);
  await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
  await el(containing("2 upozornění k souboru"));
  assert.deepEqual(await examples(), expected);
  await click(byText("Zrušit", "button"));
  await gone(By.css("[aria-modal]"));
});

test("nový rodokmen z GEDCOM", async () => {
  await driver.executeScript("window.__gedcomPick = arguments[0]", [ged, path.join(dir, "novy.atavia")]);
  await menu("Soubor", "Importovat", "Nový rodokmen z GEDCOM…");
  await (await inModal(By.css("button.primary"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Načtena 1 osoba. Upozornění: 2 (Rodokmen → Údaje o rodokmenu)."));
  await menu("Rodokmen", "Údaje o rodokmenu");
  await el(byText("Načteno z GEDCOM", "h3"));
  assert.deepEqual(await examples(), expected);
  if (process.env.SHOT) writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");
});

test("rodné příjmení ženy ze souboru, který ho neoznačuje", async () => {
  const file = path.join(dir, "rodna.ged");
  writeFileSync(
    file,
    ["0 HEAD", "1 SOUR SKRIPT", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8", "0 @a@ INDI", "1 NAME Marie /Dvořáková/", "1 SEX F",
      "0 @b@ INDI", "1 NAME Jan /Novák/", "1 SEX M", "0 @f@ FAM", "1 HUSB @b@", "1 WIFE @a@", "1 MARR", "2 DATE 1900", "0 TRLR", ""].join("\n"),
  );
  await driver.navigate().refresh();
  // počká se, až se znovu otevře rodokmen z předchozího testu a nabídky se překreslí
  await el(containing("1 z 1 osob"));
  await settled();
  for (const [checked, warnings] of [[true, " Upozornění: 1 "], [false, null]]) {
    await driver.executeScript("window.__gedcomPick = arguments[0]", [file, path.join(dir, `rodna-${checked}.atavia`)]);
    await menu("Soubor", "Importovat", "Nový rodokmen z GEDCOM…");
    const box = await inModal(By.xpath(".//label[contains(., 'jen rodné příjmení')]/input"));
    assert.equal(await box.isSelected(), true);
    if (!checked) await box.click();
    await (await inModal(By.css("button.primary"))).click();
    await gone(By.css("[aria-modal]"));
    await el(containing(warnings ? `Načteny 2 osoby.${warnings}` : "Načteny 2 osoby."));
    await menu("Rodokmen", "Údaje o rodokmenu");
    await el(byText("Načteno z GEDCOM", "h3"));
    const text = await driver.executeScript("return document.body.textContent");
    assert.equal(text.includes("doplněné po manželovi"), checked);
    if (checked && process.env.SHOT_NAMES) writeFileSync(process.env.SHOT_NAMES, await driver.takeScreenshot(), "base64");
    await (await inModal(byText("Zavřít", "button"))).click();
    await gone(By.css("[aria-modal]"));
  }
});
