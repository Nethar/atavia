// Formuláře osob v PDF: okno z karty osoby a z nabídky Export.
import { test } from "node:test";
import { By, byText, click, containing, el, gone, inModal, modal, newTreeWithPerson, useApp, menu, cardMore } from "./helpers.mjs";

useApp();

test("formuláře osob: volba osob a počet formulářů", async () => {
  await newTreeWithPerson();
  await cardMore("Formulář (PDF)…");
  await modal();
  await el(containing("Vybraná osoba: Jan Testovací"));
  await el(containing("Vytvoří se 1 formulář."));
  await (await inModal(By.xpath(".//label[contains(., 'Prázdný formulář')]/input"))).click();
  await el(containing("Vytvoří se 1 formulář."));
  // nikdo nemá vyplněno méně než 1 %
  const pct = await inModal(By.css('input[aria-label="Procento vyplněných údajů"]'));
  await pct.clear();
  await pct.sendKeys("1");
  await el(containing("Žádná osoba nevyhovuje zadání."));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await menu("Tisk a export", "Formuláře osob (PDF)…");
  await (await inModal(By.xpath(".//label[contains(., 'Všechny osoby')]/input"))).click();
  await el(containing("Vytvoří se 1 formulář."));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
