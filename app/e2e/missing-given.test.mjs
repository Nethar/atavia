// Osoba zadaná bez křestního jména, jen s rodným příjmením: na kartě musí zůstat pole
// pro jméno i příjmení, aby šla doplnit. Data jsou syntetická.
import { test } from "node:test";
import { assert, By, byText, click, containing, el, gone, inModal, Key, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

test("ženě bez křestního jména jde jméno doplnit na kartě", async () => {
  await newTreeWithPerson();
  await click(containing("Přidat sourozence", "button"));
  await modal();
  // příjmení rodiny se volbou ženy přesune do rodného, hlavní jméno zůstane prázdné
  await (await inModal(By.xpath(".//label[contains(., 'žena')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await click(By.xpath("//button[@data-id][contains(normalize-space(.), 'Testovací') and not(contains(., 'Jan'))]"));
  await el(byText("Testovací", "h1"));
  const given = await el(By.css('.card-editor input[placeholder="Jméno"]'));
  await el(By.css('.card-editor input[placeholder="Příjmení"]'));
  const birth = await el(By.css(".card-editor [data-birth-surname] input"));
  assert.equal(await birth.getAttribute("value"), "Testovací");
  await given.sendKeys("Anna", Key.TAB);
  await el(containing("Anna Testovací", "h1"));
});
