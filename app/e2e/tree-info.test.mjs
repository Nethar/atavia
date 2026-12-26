// Údaje o rodokmenu (Rodokmen › Údaje o rodokmenu): úprava a vrácení přes Zpět.
import assert from "node:assert/strict";
import { test } from "node:test";
import { By, Key, byText, click, containing, driver, el, gone, newTreeWithPerson, type, useApp, menu } from "./helpers.mjs";

useApp();

const windowTitle = () =>
  driver.executeAsyncScript(
    "const done = arguments[0]; window.__TAURI_INTERNALS__.invoke('plugin:window|title', { label: 'main' }).then(done, (e) => done(String(e)))",
  );

test("údaje o rodokmenu jdou upravit a vrátit", async () => {
  await newTreeWithPerson();
  await menu("Rodokmen", "Údaje o rodokmenu");
  await el(containing("Zatím nevyplněno"));
  await click(byText("Upravit", "button"));
  await type(By.xpath("//label[span='Autor']/input"), "Jan Testovací");
  await type(By.xpath("//label[span='Spolupracovali']/textarea"), "Marie Testovací");
  await click(byText("Hotovo", "button"));
  await el(byText("Jan Testovací", "td"));
  await el(byText("Marie Testovací", "td"));
  await click(By.css('button[title^="Zpět: úprava údajů o rodokmenu"]'));
  await el(containing("Zatím nevyplněno"));
  await gone(byText("Marie Testovací", "td"));

  // úpravu uloží i klávesa Esc (bez otázky, jako zavření okna)
  await click(byText("Upravit", "button"));
  const author = await el(By.xpath("//label[span='Autor']/input"));
  await author.sendKeys("Eva Testovací");
  await author.sendKeys(Key.ESCAPE);
  await el(byText("Eva Testovací", "td"));
});

test("název v horní liště otevře údaje a jeho změna nepřejmenuje soubor", async () => {
  await newTreeWithPerson();
  const name = By.css("header .tree-name");
  const hint = await (await el(name)).getAttribute("title");
  const file = hint.match(/^Název rodokmenu · soubor (.+\.atavia) · kliknutím změníte$/)?.[1];
  assert.ok(file, hint);
  await click(name);
  await click(byText("Upravit", "button"));
  await el(containing("změna názvu nepřejmenuje soubor"));
  const input = await el(By.xpath("//label[span='Název']/input"));
  await input.clear();
  await input.sendKeys("Rod Testovacích");
  await click(byText("Hotovo", "button"));
  await el(byText("Rod Testovacích", "button"));
  assert.equal(await (await el(name)).getAttribute("title"), hint);
  // v titulku okna je název i soubor
  await driver.wait(async () => (await windowTitle()) === `Rod Testovacích (soubor ${file}) — Atavia 2`, 5000);

  // bez názvu se ukáže jméno souboru bez přípony
  await click(byText("Upravit", "button"));
  await (await el(By.xpath("//label[span='Název']/input"))).sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  await click(byText("Hotovo", "button"));
  await el(By.xpath(`//header//button[contains(@class,'tree-name')][normalize-space(.)='${file.replace(/\.atavia$/, "")}']`));
  // soubor zůstává v titulku, i když se jmenuje stejně jako rodokmen
  await driver.wait(async () => (await windowTitle()) === `${file.replace(/\.atavia$/, "")} (soubor ${file}) — Atavia 2`, 5000);
});
