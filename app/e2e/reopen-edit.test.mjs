// Okno Upravit nebo Svazek otevřené hned po uložení (dřív, než se karta stihne načíst znovu)
// ukazuje uložené údaje, takže další uložení nepřepíše předchozí změnu. Syntetická data.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const field = (placeholder) => inModal(By.css(`input[placeholder="${placeholder}"]`));
const value = async (placeholder) => (await field(placeholder)).getAttribute("value");
const close = async () => {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
};
/** Zavře okno a ve chvíli, kdy zmizí, klikne na tlačítko `label` (rychleji, než by to stihl test). */
const closeAndReopen = (label) =>
  driver.executeAsyncScript(
    `const [label, done] = arguments;
     const button = (root, text) => [...root.querySelectorAll('button')].find((b) => b.textContent.trim() === text);
     const seen = new MutationObserver(() => {
       if (document.querySelector('[aria-modal]')) return;
       seen.disconnect();
       button(document, label).click();
       done();
     });
     seen.observe(document.body, { childList: true, subtree: true });
     button(document.querySelector('[aria-modal]'), 'Zavřít').click();`,
    label,
  );

test("osoba: druhá rychlá úprava nepřepíše první", async () => {
  await newTreeWithPerson();
  await click(byText("Upravit", "button"));
  await modal();
  await (await field("Příjmení")).sendKeys("X");
  const first = await value("Příjmení");
  assert.notEqual(first, "Testovací");
  await closeAndReopen("Upravit");
  await modal();
  assert.equal(await value("Příjmení"), first);
  await (await field("Jméno")).sendKeys("Y");
  const given = await value("Jméno");
  await close();
  await el(containing(`${given} ${first}`, "h1"));
});

test("svazek: druhá rychlá úprava nepřepíše první", async () => {
  await click(byText("+ Přidat partnera", "button"));
  await modal();
  await (await field("Jméno")).sendKeys("Eva");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await click(byText("upravit", "button"));
  await modal();
  await (await inModal(By.css("input.date"))).sendKeys("12.5.1921");
  await closeAndReopen("upravit");
  await modal();
  assert.equal(await (await inModal(By.css("input.date"))).getAttribute("value"), "12.5.1921");
  await close();
  await el(containing("12.5.1921"));
});
