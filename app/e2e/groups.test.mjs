// Skupiny: správce, naplnění (hromadné vyplnění údaje skupině je v bulk.test.mjs), filtr seznamu podle skupiny, nepřipojené osoby,
// zaškrtávání skupin ve formuláři osoby a nabídnutí aktivní skupiny nové osobě.
import { test } from "node:test";
import { assert, By, byText, click, containing, el, gone, inModal, modal, useApp } from "./helpers.mjs";
import { closeModal, familyTree, openTool } from "./search-data.mjs";

useApp();

test("správce skupin a naplnění", async () => {
  await familyTree();
  await openTool("Skupiny…");
  await (await inModal(By.css('input[aria-label="Název nové skupiny"]'))).sendKeys("Muži");
  await (await inModal(byText("Vytvořit", "button"))).click();
  await el(containing("členů: 0"));
  await (await inModal(byText("+ všechny ženy", "button"))).click();
  await el(containing("Počet členů skupiny: 0"));
  await (await inModal(byText("+ všichni muži", "button"))).click();
  await el(containing("Počet členů skupiny: 2"));
  // přejmenování
  await (await inModal(byText("Přejmenovat", "button"))).click();
  const name = await inModal(By.css('input[aria-label="Nový název"]'));
  await name.clear();
  await name.sendKeys("Testovací");
  await (await inModal(byText("Přejmenovat", "button"))).click();
  await el(containing("Testovací", "h3"));
  await closeModal();
});

test("filtr seznamu a nepřipojené osoby", async () => {
  const filter = await el(By.css('select[aria-label="Filtr seznamu"]'));
  await filter.findElement(By.xpath(".//option[normalize-space(.)='nepřipojené osoby']")).click();
  await el(containing("0 z 2 osob"));
  await filter.findElement(By.xpath(".//option[starts-with(normalize-space(.), 'Testovací')]")).click();
  await el(containing("2 z 2 osob"));
});

test("skupiny ve formuláři osoby a aktivní skupina", async () => {
  // nová osoba se nabídne do skupiny vybrané v seznamu
  await click(byText("+ Osoba", "button"));
  await modal();
  await el(containing("Osoba se přidá do skupiny „Testovací“"));
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Marta");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("3 z 3 osob"));

  // odebrání ze skupiny ve formuláři
  await click(byText("Upravit", "button"));
  const box = await inModal(By.xpath(".//section[contains(@class,'groups')]//label[contains(., 'Testovací')]/input"));
  assert.ok(await box.isSelected(), "Marta je ve skupině");
  await box.click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("2 z 3 osob"));
  await el(By.css('select[aria-label="Filtr seznamu"]')).then((f) => f.findElement(By.xpath(".//option[normalize-space(.)='nepřipojené osoby']")).click());
  await el(containing("1 z 3 osob"));
  await el(By.css('select[aria-label="Filtr seznamu"]')).then((f) => f.findElement(By.xpath(".//option[normalize-space(.)='všechny osoby']")).click());
  await el(containing("3 z 3 osob"));
});
