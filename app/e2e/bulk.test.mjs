// Hromadné úpravy: vyplnění údaje skupině, mazání s výběrem příbuzných a návrat tlačítkem Zpět;
// nový rodokmen z vybraných osob.
import { test } from "node:test";
import { By, byText, click, containing, el, gone, inModal, useApp } from "./helpers.mjs";
import { closeModal, familyTree, openTool } from "./search-data.mjs";

useApp();

test("hromadné vyplnění údaje skupině", async () => {
  await familyTree();
  await openTool("Skupiny…");
  await (await inModal(By.css('input[aria-label="Název nové skupiny"]'))).sendKeys("Muži");
  await (await inModal(byText("Vytvořit", "button"))).click();
  // rodokmen je v souboru: založení skupiny se zapíše na disk, na Windows chvíli trvá
  await el(byText("+ všichni muži", "button"));
  await (await inModal(byText("+ všichni muži", "button"))).click();
  await el(containing("Počet členů skupiny: 2"));
  await closeModal();
  await openTool("Hromadné úpravy…");
  // výběr celé skupiny místo jedné osoby
  await (await inModal(byText("Zrušit výběr", "button"))).click();
  await (await inModal(By.xpath(".//select[@aria-label='Skupina']/option[starts-with(normalize-space(.), 'Muži')]"))).click();
  await (await inModal(byText("přidat", "button"))).click();
  await el(containing("Vybráno: 2 z 2"));
  await (await inModal(By.xpath(".//option[normalize-space(.)='Národnost']"))).click();
  await (await inModal(By.css('input[aria-label="Vyplnit text"]'))).sendKeys("česká");
  await (await inModal(byText("Vyplnit vybraným (2)", "button"))).click();
  await el(containing("Změněno osob: 2"));
  await closeModal();
  await el(containing("česká"));
});

test("hromadné mazání a Zpět", async () => {
  await click(containing("Testovací Jan", "button"));
  await openTool("Hromadné úpravy…");
  await (await inModal(byText("Smazat osoby", "button"))).click();
  // vybraná je osoba z hlavního okna, přidají se předci
  await el(containing("Vybráno: 1 z 2"));
  await (await inModal(byText("předky", "button"))).click();
  await el(containing("Vybráno: 2 z 2"));
  await (await inModal(byText("Smazat vybrané (2)", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("0 z 0 osob"));
  // bez dotazu; vrátit jde i z oznámení dole
  await click(By.xpath("//div[contains(@class,'toast')]//button[normalize-space(.)='Zpět']"));
  await el(containing("2 z 2 osob"));
});

test("nový rodokmen z vybraných osob", async () => {
  await click(containing("Testovací Josef", "button"));
  await openTool("Nový rodokmen z vybraných osob…", "Soubor");
  await el(containing("Vybráno: 1 z 2"));
  await (await inModal(byText("Vytvořit nový rodokmen (1)", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("1 z 1 osob"));
  await el(containing("– výběr"));
  await el(containing("Josef Testovací", "h1"));
});
