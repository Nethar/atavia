// Připojení vlastního potomka jako rodiče: hláška řekne proč, ukáže vztah a připojit nejde.
// Syntetická data (Jan a jeho otec Josef).
import { test } from "node:test";
import { assert, By, byText, click, containing, el, gone, inModal, modal, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

test("syn nejde připojit jako otec a tlačítko ukáže jejich vztah", async () => {
  await familyTree();
  await click(containing("Josef Testovací", "button"));
  await el(containing("Josef Testovací", "h1"));
  await click(byText("+ Přidat otce", "button"));
  await modal();
  await click(byText("Osoba z rodokmenu", "button"));
  await (await inModal(By.xpath(".//*[self::button or self::li or @role='option'][contains(., 'Jan')]"))).click();
  await el(containing("Jan Testovací nemůže být otcem: Josef Testovací je jeho předek (otec)."));
  assert.equal(await (await inModal(byText("Přidat", "button"))).isEnabled(), false);

  await click(byText("Ukázat vztah", "button"));
  await el(containing("Cesta přes rodokmen"));
  await el(containing("syn", "strong"));
  // osoba z cesty otevře svou kartu a obě okna zavře
  await click(By.xpath("//ol[contains(@class,'path')]//button[contains(., 'Jan')]"));
  await gone(By.css("[aria-modal]"));
  await el(containing("Jan Testovací", "h1"));
});
