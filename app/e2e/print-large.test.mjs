// Tisk velkého stromu: na jednu stránku s nečitelně malým písmem okno upozorní
// a nabídne plakát nebo více stránek k slepení. Syntetická data.
import { test } from "node:test";
import { assert, By, driver, el, gone, inModal, menu, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

test("Na jednu stránku s malým písmem nabídne plakát nebo více stránek", async () => {
  await newTreeWithPerson();
  // vějíř je široký, na A5 s okraji 50 mm vyjde písmo hluboko pod 5 pt
  await menu("Tisk a export", "Vějířový graf…");
  await el(By.css("svg g.segment"));
  await menu("Tisk a export", "Tisk stromu…");
  await modal();
  await (await inModal(By.css("input[value='fit']"))).click();
  const paper = await inModal(By.xpath(".//select[option[@value='A5']]"));
  await driver.executeScript(
    "arguments[0].value = 'A5'; arguments[0].dispatchEvent(new Event('change', { bubbles: true }));",
    paper,
  );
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
  await margin.clear();
  await margin.sendKeys("10");
  await gone(By.css("[aria-modal] [data-small-text]"));
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));
});
