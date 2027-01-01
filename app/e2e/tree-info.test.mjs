// Údaje o rodokmenu (Rodokmen › Údaje o rodokmenu): úprava a vrácení přes Zpět.
import assert from "node:assert/strict";
import { test } from "node:test";
import { By, Key, byText, click, containing, driver, el, gone, inModal, newTreeWithPerson, type, useApp, menu } from "./helpers.mjs";

useApp();

const windowTitle = () =>
  driver.executeAsyncScript(
    "const done = arguments[0]; window.__TAURI_INTERNALS__.invoke('plugin:window|title', { label: 'main' }).then(done, (e) => done(String(e)))",
  );

const field = (label) => By.xpath(`//*[@aria-modal]//label[span='${label}']/*[self::input or self::textarea]`);
const value = async (label) => (await el(field(label))).getAttribute("value");
const openInfo = async () => {
  await menu("Rodokmen", "Údaje o rodokmenu");
  await el(field("Název"));
};
const close = async () => {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
};

test("údaje o rodokmenu se píšou rovnou a uloží se samy", async () => {
  await newTreeWithPerson();
  await openInfo();
  assert.equal(await value("Autor"), "");
  await type(field("Autor"), "Jan Testovací");
  await type(field("Spolupracovali"), "Marie Testovací");
  await close();
  await openInfo();
  assert.equal(await value("Autor"), "Jan Testovací");
  assert.equal(await value("Spolupracovali"), "Marie Testovací");
  await close();
  // každé políčko je vlastní krok Zpět
  await click(By.css('button[title^="Zpět: úprava údajů o rodokmenu"]'));
  await openInfo();
  await driver.wait(async () => (await value("Spolupracovali")) === "", 5000);
  assert.equal(await value("Autor"), "Jan Testovací");

  // klávesa Esc zavře okno a rozepsané uloží
  const author = await el(field("Autor"));
  await author.clear();
  await author.sendKeys("Eva Testovací", Key.ESCAPE);
  await gone(By.css("[aria-modal]"));
  await openInfo();
  assert.equal(await value("Autor"), "Eva Testovací");

  // heslo má vlastní okno
  await el(containing("Rodokmen zatím heslem chráněný není."));
  await (await inModal(byText("Nastavit heslo…", "button"))).click();
  await el(By.css('[aria-modal][aria-label="Heslo k rodokmenu"]'));
  await gone(By.css('[aria-modal][aria-label="Údaje o rodokmenu"]'));
  await close();
});

test("název v horní liště otevře údaje a jeho změna nepřejmenuje soubor", async () => {
  await newTreeWithPerson();
  const name = By.css("header .tree-name");
  const hint = await (await el(name)).getAttribute("title");
  const file = hint.match(/^Název rodokmenu · soubor (.+\.atavia) · kliknutím změníte$/)?.[1];
  assert.ok(file, hint);
  await click(name);
  await el(containing("změna názvu nepřejmenuje soubor"));
  const input = await el(field("Název"));
  await input.clear();
  await input.sendKeys("Rod Testovacích");
  await close();
  await el(byText("Rod Testovacích", "button"));
  assert.equal(await (await el(name)).getAttribute("title"), hint);
  // v titulku okna je název i soubor
  await driver.wait(async () => (await windowTitle()) === `Rod Testovacích (soubor ${file}) — Atavia 2`, 5000);

  // bez názvu se ukáže jméno souboru bez přípony
  await click(name);
  await (await el(field("Název"))).sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  await close();
  await el(By.xpath(`//header//button[contains(@class,'tree-name')][normalize-space(.)='${file.replace(/\.atavia$/, "")}']`));
  // soubor zůstává v titulku, i když se jmenuje stejně jako rodokmen
  await driver.wait(async () => (await windowTitle()) === `${file.replace(/\.atavia$/, "")} (soubor ${file}) — Atavia 2`, 5000);
});
