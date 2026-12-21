// Odhad pohlaví nové osoby podle jména: ze seznamu jmen, ze stejných jmen v rodokmenu,
// ruční volba má přednost. Data jsou syntetická.
import { test } from "node:test";
import { assert, By, byText, click, containing, el, gone, inModal, Key, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const radio = (label) => inModal(By.xpath(`.//label[contains(., '${label}')]/input`));

async function typeGiven(text) {
  const given = await inModal(By.css('input[placeholder="Jméno"]'));
  await given.clear();
  await given.sendKeys(text, Key.TAB);
}

test("pohlaví nového dítěte se odhadne ze jména, dokud ho nezvolím sám", async () => {
  await newTreeWithPerson();
  await click(containing("Přidat dítě", "button"));
  await modal();
  assert.equal(await (await radio("neznámé")).isSelected(), true);
  await typeGiven("Vojtěch");
  assert.equal(await (await radio("muž")).isSelected(), true);
  // oprava jména změní i odhad
  await typeGiven("Ludmila");
  assert.equal(await (await radio("žena")).isSelected(), true);
  await typeGiven("Saša");
  assert.equal(await (await radio("neznámé")).isSelected(), true);
  // ruční volba má přednost
  await (await radio("muž")).click();
  await typeGiven("Marie");
  assert.equal(await (await radio("muž")).isSelected(), true);
  await typeGiven("Kryšpínek");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // jméno, které zná jen tento rodokmen, se odhadne podle jeho nositelů
  await el(containing("Jan Testovací", "h1"));
  await click(byText("+ Dítě", "button"));
  await modal();
  await typeGiven("Kryšpínek");
  assert.equal(await (await radio("muž")).isSelected(), true);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("příjmení nového příbuzného: ženský tvar podle odhadu, mužský se z ženského neodvozuje", async () => {
  await newTreeWithPerson();
  // syn Petr Kurek
  await click(containing("Přidat dítě", "button"));
  await modal();
  await typeGiven("Petr");
  const surname = await inModal(By.css('input[placeholder="Příjmení"]'));
  await surname.clear();
  await surname.sendKeys("Kurek", Key.TAB);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await click(containing("Kurek Petr", "button"));
  await el(containing("Petr Kurek", "h1"));
  // jeho dcera: Kurek → Kurková (pohyblivé e)
  await click(containing("Přidat dítě", "button"));
  await modal();
  await typeGiven("Marie");
  assert.equal(await (await radio("žena")).isSelected(), true);
  // příjmení rodiny je rodné („rozená“), hlavní zůstane pro příjmení po sňatku
  assert.equal(await (await inModal(By.css('[data-birth-surname] input'))).getAttribute("value"), "Kurková");
  assert.equal(await (await inModal(By.css('input[placeholder="Příjmení"]'))).getAttribute("value"), "");
  // když jméno opravím na mužské, příjmení se vrátí do hlavního
  await typeGiven("Pavel");
  assert.equal(await (await radio("muž")).isSelected(), true);
  assert.equal(await (await inModal(By.css('input[placeholder="Příjmení"]'))).getAttribute("value"), "Kurek");
  await typeGiven("Marie");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await click(containing("Kurková Marie", "button"));
  await el(containing("Marie Kurková", "h1"));
  // syn ženy bez partnera: z „Kurková“ se nevymyslí „Kurk“, příjmení zůstane prázdné
  await click(containing("Přidat dítě", "button"));
  await modal();
  assert.equal(await (await inModal(By.css('input[placeholder="Příjmení"]'))).getAttribute("value"), "");
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // sestra Petra: ruční volba ženy přesune příjmení rodiny do rodného
  await click(containing("Kurek Petr", "button"));
  await el(containing("Petr Kurek", "h1"));
  await click(containing("Přidat sourozence", "button"));
  await modal();
  await (await radio("žena")).click();
  assert.equal(await (await inModal(By.css('[data-birth-surname] input'))).getAttribute("value"), "Kurková");
  await typeGiven("Anna");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Kurková Anna", "button"));
});
