// GEDCOM: okna importu a exportu z nabídek (výběr souboru je systémové okno,
// samotný převod testují testy jádra v crates/atavia-core/tests/gedcom.rs).
import { test } from "node:test";
import assert from "node:assert/strict";
import { byText, click, containing, el, gone, inModal, By, newTreeWithPerson, useApp, menu } from "./helpers.mjs";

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
