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
});
