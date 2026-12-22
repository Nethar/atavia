// Hledat předka online (tlačítko na kartě osoby).
import { test } from "node:test";
import { By, byText, containing, click, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

test("hledat online z karty osoby", async () => {
  await newTreeWithPerson();
  await click(byText("Hledat online", "button"));
  await modal();
  await el(containing("Jan Testovací"));
  // bez místa narození nejde určit archiv, servery se nabídnou i tak
  await el(containing("Místo narození ani křtu není vyplněné"));
  await el(byText("FamilySearch", "button"));
  await el(byText("Kde jsme", "button"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
