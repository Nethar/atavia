// Rozšířené hledání: slova ve zvolených polích a data, klik na výsledek otevře osobu.
import { test } from "node:test";
import { assert, By, byText, containing, el, gone, inModal, useApp } from "./helpers.mjs";
import { closeModal, familyTree, openTool } from "./search-data.mjs";

useApp();

// tlačítko v okně (v hlavní liště je také „Hledat“, proto hledání jen uvnitř okna)
const SUBMIT = By.xpath(".//button[normalize-space(.)='Hledat']");

test("hledání slov ve zvoleném poli", async () => {
  await familyTree();
  await openTool("Podrobné hledání…");
  await (await inModal(By.css('input[aria-label="Hledaná slova"]'))).sendKeys("trebic");
  await (await inModal(SUBMIT)).click();
  // jen jména jsou zaškrtnutá: místo narození se neprohledává
  await el(containing("Nalezeno: 0"));
  // po hledání se volby polí sbalí, aby byly vidět výsledky
  await (await inModal(By.xpath(".//summary[contains(., 'Hledat v:')]"))).click();
  await (await inModal(By.xpath(".//label[contains(., 'Místo narození')]/input"))).click();
  await (await inModal(SUBMIT)).click();
  await el(containing("Nalezeno: 1"));
  await el(containing("Místo narození: Třebíč"));
  // klik přejde na osobu
  await (await inModal(By.xpath(".//ul[contains(@class,'hits')]//button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Jan Testovací", "h1"));
});

test("hledání v datech od–do", async () => {
  await openTool("Podrobné hledání…");
  // poslední hledání zůstalo
  assert.equal(await (await inModal(By.css('input[aria-label="Hledaná slova"]'))).getAttribute("value"), "trebic");
  await (await inModal(byText("Data", "button"))).click();
  await (await inModal(By.xpath(".//option[normalize-space(.)='od – do']"))).click();
  await (await inModal(By.css('input[aria-label="Datum"]'))).sendKeys("1940");
  await (await inModal(By.css('input[aria-label="Datum do"]'))).sendKeys("1960");
  await (await inModal(SUBMIT)).click();
  await el(containing("Nalezeno: 1"));
  await el(containing("Josef Testovací"));
  await closeModal();
});
