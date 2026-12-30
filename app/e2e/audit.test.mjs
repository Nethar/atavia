// Kontrola celého rodokmenu: seznam rozporů a přechod na osobu.
import { test } from "node:test";
import { By, byText, click, containing, el, gone, inModal, useApp } from "./helpers.mjs";
import { familyTree, openTool } from "./search-data.mjs";

useApp();

test("kontrola rodokmenu najde otce mladšího než syn", async () => {
  await familyTree();
  await openTool("Kontrola rodokmenu…");
  await el(containing("Otec Josef Testovací se narodil až po narození dítěte."));
  await (await inModal(By.xpath(".//ul[contains(@class,'issues')]//button[contains(., 'Otec Josef')]"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Jan Testovací", "h1"));
});

test("z kontroly vede tlačítko na Možné duplicity", async () => {
  await openTool("Kontrola rodokmenu…");
  await click(byText("Možné duplicity…", "button"));
  await el(By.css('[aria-label="Možné duplicity"]'));
});
