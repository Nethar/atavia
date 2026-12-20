// Životopis osoby (tlačítko na kartě) a kniha rodu (nabídka Export).
import { test } from "node:test";
import { By, byText, click, containing, el, gone, inModal, modal, newTreeWithPerson, useApp, menu } from "./helpers.mjs";

useApp();

test("životopis z karty osoby a kniha rodu", async () => {
  await newTreeWithPerson();
  await click(byText("Životopis", "button"));
  await modal();
  await el(containing("Datum ani místo narození osoby Jan Testovací nejsou známé."));
  await el(byText("Kopírovat text", "button"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  await el(containing("Výchozí osoba: Jan Testovací"));
  await el(containing("V knize bude 1 osoba."));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
