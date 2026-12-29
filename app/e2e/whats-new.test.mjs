// Okno Co je nového: listování mezi velkými novinkami a odkaz na web. V testech se samo
// neukazuje, novinky dostane událostí. Obrázek je logo programu, texty jsou smyšlené.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, useApp } from "./helpers.mjs";

useApp();

const show = (items) =>
  driver.executeScript("window.__helpOpened = []; window.dispatchEvent(new CustomEvent('whats-new-preview', { detail: arguments[0] }))", items);
const item = (n) => ({ id: `n${n}`, version: `2.9.${n}`, help: `kapitola-${n}`, title: `Novinka ${n}`, text: "Popis novinky.", image: "/logo.svg" });
const older = By.css('[aria-label="Starší novinka"]');
const newer = By.css('[aria-label="Novější novinka"]');

test("šipkami ke starší novince a zpět, odkaz vede na její kapitolu", async () => {
  await show([item(2), item(1)]);
  await el(byText("Novinka 2", "h3"));
  await el(byText("Novinka ve verzi 2.9.2", "p"));
  await el(byText("1 z 2", "span"));
  assert.equal(await (await el(newer)).isEnabled(), false);
  await click(older);
  await el(byText("Novinka 1", "h3"));
  await el(byText("Novinka ve verzi 2.9.1", "p"));
  assert.equal(await (await el(older)).isEnabled(), false);
  await click(byText("Podrobnosti na webu", "button"));
  assert.match((await driver.executeScript("return window.__helpOpened"))[0], /#kapitola-1$/);
  await click(newer);
  await el(byText("Novinka 2", "h3"));
  await click(byText("Zavřít", "button"));
  await gone(By.css("[aria-modal]"));
});

test("jediná novinka je bez šipek", async () => {
  await show([item(3)]);
  await el(byText("Novinka 3", "h3"));
  assert.equal((await driver.findElements(older)).length, 0);
  await click(byText("Zavřít", "button"));
  await gone(By.css("[aria-modal]"));
});
