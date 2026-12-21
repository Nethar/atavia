// Tisk velkého stromu: na jednu stránku s nečitelně malým písmem okno upozorní
// a nabídne plakát nebo více stránek k slepení. Syntetická data.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, menu, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

/** Přidá k zobrazené osobě rodiče tlačítkem na kartě. */
async function addParent(button, given) {
  await click(byText(button, "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

/** Vybere hodnotu v rozbalovacím seznamu okna. */
async function choose(option) {
  const select = await inModal(By.xpath(`.//select[option[@value='${option}']]`));
  await driver.executeScript(
    "arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change', { bubbles: true }));",
    select,
    option,
  );
}

test("Na jednu stránku s malým písmem nabídne plakát nebo více stránek", async () => {
  await newTreeWithPerson();
  // vějíř s rodiči je široký, na A5 na výšku s okraji 50 mm vyjde písmo hluboko pod 5 pt
  await addParent("+ Přidat otce", "Josef");
  await addParent("+ Přidat matku", "Marie");
  await menu("Tisk a export", "Vějířový graf…");
  await el(By.css("svg g.segment:not(.empty)"));
  await menu("Tisk a export", "Tisk stromu…");
  await modal();
  await (await inModal(By.css("input[value='fit']"))).click();
  await choose("A5");
  await choose("portrait");
  const margin = await inModal(By.css("input[type='number'][max='50']"));
  await margin.clear();
  await margin.sendKeys("50");
  const warning = await el(By.css("[aria-modal] [data-small-text]"));
  assert.match(await warning.getText(), /pt/);

  await (await inModal(By.xpath(".//button[normalize-space(.)='Tisknout jako plakát']"))).click();
  await gone(By.css("[aria-modal] [data-small-text]"));
  assert.equal(await (await inModal(By.css("input[value='poster']"))).isSelected(), true);
  // okno si pamatuje rozložení: vrátit výchozí
  await (await inModal(By.css("input[value='fit']"))).click();
  await choose("A4");
  await choose("auto");
  await margin.clear();
  await margin.sendKeys("10");
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));
});
