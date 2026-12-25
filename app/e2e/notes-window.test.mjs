// Poznámky osoby ve velkém okně: čtení od začátku, psaní, uložení po zavření, uzamčená osoba. Syntetická data.
import { test } from "node:test";
import { assert, By, click, containing, driver, el, gone, Key, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const small = By.css("section[data-pane='notes'] textarea");
const large = By.css("[data-notes-window]");
const enlarge = By.css("section[data-pane='notes'] .enlarge");
const lines = Array.from({ length: 60 }, (_, i) => `Řádek ${i + 1}`).join("\n");
const value = async (locator) => (await el(locator)).getAttribute("value");
const escape = () => driver.actions().sendKeys(Key.ESCAPE).perform();

test("dlouhá poznámka se otevře od začátku a políčko na kartě se nezvětší", async () => {
  await newTreeWithPerson();
  const field = await el(small);
  const { height } = await field.getRect();
  // sendKeys konce řádků nepíše, text se vloží najednou
  await driver.executeScript("const f=arguments[0];f.focus();f.value=arguments[1];f.dispatchEvent(new Event('input',{bubbles:true}));f.blur()", field, lines);
  await el(containing("✓ Uloženo"));
  assert.equal((await field.getRect()).height, height);
  await click(enlarge);
  await el(containing("Poznámky: Jan Testovací", "h2"));
  const window = await el(large);
  assert.equal(await window.getAttribute("value"), lines);
  assert.equal(await driver.executeScript("return arguments[0].scrollTop", window), 0);
  assert.ok((await window.getRect()).height > 3 * height);
});

test("text napsaný ve velkém okně se po Esc uloží a jde vrátit", async () => {
  // píše se rovnou (sendKeys na políčku by kurzor přesunul na konec)
  await driver.actions().sendKeys("Začátek. ").perform();
  await escape();
  await gone(large);
  assert.equal(await value(small), `Začátek. ${lines}`);
  await driver.sleep(1500);
  await menu("Úpravy", "Zpět");
  await driver.wait(async () => (await value(small)) === lines, 5000, "Zpět vrátí původní text");
});

test("Alt+Enter otevře okno na místě kurzoru", async () => {
  const field = await el(small);
  await driver.executeScript("arguments[0].focus(); arguments[0].setSelectionRange(5, 5)", field);
  await driver.actions().keyDown(Key.ALT).sendKeys(Key.ENTER).keyUp(Key.ALT).perform();
  assert.equal(await driver.executeScript("return arguments[0].selectionStart", await el(large)), 5);
  assert.equal(await value(large), lines);
  await escape();
  await gone(large);
});

test("u uzamčené osoby jde text jen číst", async () => {
  await click(By.xpath("//section[@data-pane='person']//label[contains(normalize-space(.),'uzamčeno')]/input"));
  await el(By.css("section[data-pane='notes'] fieldset:disabled"));
  await click(enlarge);
  assert.ok(await (await el(large)).getAttribute("readonly"));
  await escape();
  await gone(large);
});

test("odkazy pod poznámkou: po opuštění políčka, nejvýš tři, zbytek se rozbalí, i u uzamčené osoby", async () => {
  const lock = By.xpath("//section[@data-pane='person']//label[contains(normalize-space(.),'uzamčeno')]/input");
  const rows = async () => (await driver.findElements(By.css("[data-note-links] a"))).length;
  await click(lock);
  await gone(By.css("section[data-pane='notes'] fieldset:disabled"));
  assert.equal(await rows(), 0, "text bez adres odkazy nemá");
  const text = ["https://example.org/1", ...Array.from({ length: 12 }, (_, i) => `https://example.org/${i + 1}`)].join("\n");
  const field = await el(small);
  await driver.executeScript(
    "const f=arguments[0];f.focus();f.value=arguments[1];f.dispatchEvent(new Event('input',{bubbles:true}))",
    field,
    text,
  );
  await driver.sleep(500);
  assert.equal(await rows(), 0, "při psaní nic nepřibude");
  await driver.executeScript("arguments[0].blur()", field);
  await el(containing("a dalších 9 odkazů", "summary"));
  assert.equal(await rows(), 3);
  await driver.sleep(1500);
  await click(lock);
  await el(By.css("section[data-pane='notes'] fieldset:disabled"));
  await click(containing("a dalších 9 odkazů", "summary"));
  await driver.wait(async () => (await rows()) === 12, 5000);
  await driver.executeScript("window.__openedLinks = []");
  await click(By.css("[data-note-links] a[href='https://example.org/2']"));
  assert.deepEqual(await driver.executeScript("return window.__openedLinks"), ["https://example.org/2"]);
});

test("⌘/Ctrl a klepnutí na adresu v políčku ji otevře", async () => {
  await click(enlarge);
  const window = await el(large);
  await driver.executeScript("arguments[0].setSelectionRange(5, 5); arguments[0].dispatchEvent(new MouseEvent('click', { ctrlKey: true, bubbles: true }))", window);
  assert.deepEqual(await driver.executeScript("return window.__openedLinks.splice(0)"), ["https://example.org/2", "https://example.org/1"]);
  await escape();
  await gone(large);
});
