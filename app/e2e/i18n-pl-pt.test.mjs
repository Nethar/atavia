// Polština a portugalština: výběr jazyka v Nastavení ukáže přeložené hlavní okno.
// Před zavřením okna (které jazyk uloží) se vrátí čeština, aby další testy začínaly česky.
import { test } from "node:test";
import { byText, click, inModal, gone, el, By, useApp } from "./helpers.mjs";

useApp();

const settingsButton = By.css("button[title='Nastavení']");
const pick = (code) => click(By.css(`#settings-language option[value='${code}']`));
const cancel = async (label) => {
  await (await inModal(By.xpath(`.//button[normalize-space(.)='${label}']`))).click();
  await gone(By.css("[aria-modal]"));
};

test("polština a portugalština v hlavním okně", async () => {
  await click(settingsButton);
  await pick("pl");
  await el(byText("Plik", "button"));
  await el(byText("Zestawienia", "button"));
  await pick("pt");
  await el(byText("Ficheiro", "button"));
  await el(byText("Relatórios", "button"));
  await pick("cs");
  await cancel("Zavřít");
  await el(byText("Otevřít rodokmen…", "button"));
});
