// Volba jazyka v Nastavení: okno se přepne hned a jazyk zůstane i po zavření okna.
// Test nakonec vrátí češtinu, aby další soubory testů začínaly česky.
import { test } from "node:test";
import { byText, click, el, inModal, gone, By, useApp } from "./helpers.mjs";

useApp();

const settingsButton = (title) => By.css(`button[title='${title}']`);
const pick = (code) => click(By.css(`#settings-language option[value='${code}']`));
const cancel = async (label) => {
  await (await inModal(By.xpath(`.//button[normalize-space(.)='${label}']`))).click();
  await gone(By.css("[aria-modal]"));
};

test("jazyk se přepne hned a zavřením okna se zapamatuje", async () => {
  await click(settingsButton("Nastavení"));
  await pick("sk");
  await el(byText("Súbor", "button"));
  await pick("en");
  await el(byText("File", "button"));
  await el(byText("Reports", "button"));
  await cancel("Close");
  await el(byText("File", "button"));

  await click(settingsButton("Settings"));
  await pick("cs");
  await el(byText("Otevřít rodokmen…", "button"));
  await cancel("Zavřít");
  await el(byText("Soubor", "button"));
});
