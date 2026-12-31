// GEDCOM: okna importu a exportu z nabídek (výběr souboru je systémové okno,
// samotný převod testují testy jádra v crates/atavia-core/tests/gedcom.rs).
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { byText, click, containing, driver, el, gone, inModal, By, newTreeWithPerson, useApp, menu } from "./helpers.mjs";
import { closeModal, familyTree, openTool } from "./search-data.mjs";

useApp();

test("import GEDCOM v nabídce Import", async () => {
  await menu("Soubor", "Importovat", "Nový rodokmen z GEDCOM…");
  await el(containing("převzít identifikátory osob ze souboru"));
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("export GEDCOM v nabídce Export", async () => {
  await newTreeWithPerson();
  await menu("Tisk a export", "GEDCOM…");
  await el(containing("GEDCOM 5.5.1"));
  await (await inModal(By.xpath(".//label[contains(., 'GEDZIP')]/input"))).click();
  await el(containing("v jednom balíčku"));
  // pracovní údaje se ve výchozím stavu exportují
  const research = await inModal(By.xpath(".//label[contains(., 'Kde už jsem hledal')]/input"));
  assert.equal(await research.isSelected(), false);
  await research.click();
  assert.equal(await research.isSelected(), true);
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("export GEDCOM jen pro skupinu osob", async () => {
  await familyTree();
  // bez skupin výběr není z čeho nabídnout
  await menu("Tisk a export", "GEDCOM…");
  await el(containing("GEDCOM 5.5.1"));
  assert.equal((await driver.findElements(containing("Osoby podle skupin", "legend"))).length, 0);
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await openTool("Skupiny…");
  await (await inModal(By.css('input[aria-label="Název nové skupiny"]'))).sendKeys("Větev");
  await (await inModal(byText("Vytvořit", "button"))).click();
  await el(containing("členů: 0"));
  await (await inModal(By.xpath(".//ul[@aria-label='Osoby']/li[contains(., 'Jan')]//input"))).click();
  await el(containing("členů: 1"));
  await closeModal();

  const only = By.css('input[aria-label="Jen skupina Větev"]');
  await menu("Tisk a export", "GEDCOM…");
  await (await inModal(only)).click();
  assert.equal(await (await inModal(only)).isSelected(), true);
  const dir = mkdtempSync(join(tmpdir(), "atavia-gedcom-"));
  const path = join(dir, "vetev.ged");
  await driver.executeScript("window.__gedcomSave = arguments[0]", path);
  await (await inModal(byText("Uložit…", "button"))).click();
  await gone(By.css("[aria-modal]"));
  const text = readFileSync(path, "utf8");
  rmSync(dir, { recursive: true, force: true });
  assert.match(text, /NAME Jan \/Testovací\//);
  assert.doesNotMatch(text, /Josef/);
  // výběr se nepamatuje, další export zase nabídne všechny osoby
  await menu("Tisk a export", "GEDCOM…");
  assert.equal(await (await inModal(only)).isSelected(), false);
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
