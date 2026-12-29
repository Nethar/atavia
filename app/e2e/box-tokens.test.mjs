// Vzhled boxů: vysvětlení údajů po najetí myší a šablona s celými daty.
import { test } from "node:test";
import { assert, By, byText, click, driver, gone, inModal, modal, newTreeWithPerson, treeLook, useApp } from "./helpers.mjs";

useApp();

test("čipy údajů mají vysvětlení s ukázkou, šablona Jméno a data", async () => {
  await newTreeWithPerson();
  await click(By.css("[data-view=tree]"));
  await treeLook();
  await click(byText("Vzhled boxů…", "button"));
  await modal();
  const years = await inModal(By.xpath(".//button[contains(@class,'chip') and normalize-space(.)='roky']"));
  const title = await years.getAttribute("title");
  assert.match(title, /jen roky/);
  assert.match(title, /Ukázka: \* 1901 † 1975/);
  // každý čip údaje osoby i svatby má vysvětlení
  const empty = await driver.executeScript(
    "return [...document.querySelectorAll('[aria-modal] .chip')].filter((b) => !b.title).map((b) => b.textContent);",
  );
  assert.deepEqual(empty, []);

  await (await inModal(byText("Jméno a data", "button"))).click();
  await driver.wait(async () => {
    const texts = await driver.findElements(By.css("[aria-modal] .preview svg text"));
    for (const t of texts) if ((await t.getText()) === "* 12.3.1901 † 5.11.1975") return true;
    return false;
  }, 5000);
  // vrátí výchozí vzhled
  await (await inModal(byText("Výchozí", "button"))).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
