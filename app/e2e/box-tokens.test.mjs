// Obsah boxů: vysvětlení údajů po najetí myší a šablona s celými daty.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, modal, newTreeWithPerson, treeLook, useApp } from "./helpers.mjs";

useApp();

/** Vybere šablonu v panelu Nastavení stromu. */
const choose = async (value) =>
  driver.executeScript(
    "arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change', { bubbles: true }))",
    await el(By.css("select[data-option='content']")),
    value,
  );
const chosen = () => driver.executeScript("return document.querySelector(\"select[data-option='content']\").value");

test("čipy údajů mají vysvětlení s ukázkou, šablona Jméno a data", async () => {
  await newTreeWithPerson();
  await click(By.css("[data-view=tree]"));
  await treeLook();
  await click(By.css("[data-edit-content]"));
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

  // hotová šablona se vybírá v panelu, okno ji ukáže v náhledu
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await choose("1");
  await click(By.css("[data-edit-content]"));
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

test("vlastní řádky se po výběru hotové šablony dají vrátit", async () => {
  assert.equal(await chosen(), "0");
  await driver.executeScript("localStorage.removeItem('treeBoxOwn')");
  // vlastní ještě nejsou: volba otevře okno a beze změny zůstane dosavadní šablona
  await choose("own");
  await modal();
  assert.equal(await chosen(), "0");
  const first = await inModal(By.css('input[aria-label="Řádek 1"]'));
  await first.sendKeys(" X");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => (await chosen()) === "own", 5000);
  const own = await driver.executeScript("return JSON.stringify(JSON.parse(localStorage.getItem('treeBox')).lines)");
  await choose("4");
  await driver.wait(async () => (await chosen()) === "4", 5000);
  await choose("own");
  await driver.wait(async () => (await driver.executeScript("return JSON.stringify(JSON.parse(localStorage.getItem('treeBox')).lines)")) === own, 5000);
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0);
  await choose("0");
  await driver.executeScript("localStorage.removeItem('treeBoxOwn')");
});
