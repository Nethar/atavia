// Pro sociální sítě: video a obrázky (tlačítko Sdílet na kartě osoby a nabídka Export).
import { test } from "node:test";
import {
  By,
  byText,
  click,
  containing,
  driver,
  el,
  gone,
  inModal,
  menu,
  modal,
  newTreeWithPerson,
  useApp,
  cardMore,
} from "./helpers.mjs";

useApp();

test("video z karty osoby: koncepty, náhled a formát", async () => {
  await newTreeWithPerson();
  await cardMore("Sdílet");
  // okno pamatuje volbu video/obrázek, proto se video zvolí výslovně
  await (await inModal(By.xpath(".//label[contains(@class, 'seg') and contains(., 'Video')]"))).click();
  await modal();
  // nový rodokmen nemá předky ani místa: strom a mapa řeknou proč
  await (
    await inModal(By.xpath(".//label[contains(., 'Rodokmen roste')]/input"))
  ).click();
  // směr se pamatuje mezi spuštěními, proto se nastaví výslovně
  const direction = (value) =>
    driver.executeScript(
      "const s = document.querySelector(\"[aria-modal] select[data-option='video-direction']\"); s.value = arguments[0]; s.dispatchEvent(new Event('change', { bubbles: true }));",
      value,
    );
  await el(By.css("[aria-modal] select[data-option='video-direction']"));
  await direction("up");
  await el(containing("Osoba nemá v rodokmenu žádné předky."));
  // k potomkům: osoba bez dětí to řekne, popisek počtu generací se změní
  await direction("down");
  await el(containing("Osoba nemá v rodokmenu žádné potomky."));
  await el(containing("Generace potomků"));
  await direction("up");
  await el(containing("Osoba nemá v rodokmenu žádné předky."));
  await (
    await inModal(By.xpath(".//label[contains(., 'Cesta rodiny')]/input"))
  ).click();
  await el(containing("nemají souřadnice"));
  // poznámka o souřadnicích otevře Správu míst nad oknem videa
  await click(byText("Otevřít Správu míst", "button"));
  await click(By.css('[aria-label="Správa míst"] button.close'));
  await gone(By.css('[aria-label="Správa míst"]'));
  // rodina v číslech jde vždy: náhled se kreslí
  await (
    await inModal(By.xpath(".//label[contains(., 'Rodina v číslech')]/input"))
  ).click();
  const canvas = await el(By.css("[aria-modal] canvas"));
  const select = await inModal(
    By.xpath(".//label[contains(., 'Formát')]/select"),
  );
  // formát se pamatuje mezi spuštěními, proto se nastaví výslovně
  const format = (value) =>
    driver.executeScript(
      "arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change', { bubbles: true }));",
      select,
      value,
    );
  const ratio = async () =>
    (await canvas.getAttribute("height")) /
    (await canvas.getAttribute("width"));
  // na výšku (9:16)
  await format("916");
  await driver.wait(
    async () => (await ratio()) > 1.5,
    10000,
    "náhled se nevykreslil na výšku",
  );
  // na šířku
  await format("169");
  await driver.wait(
    async () => (await ratio()) < 0.66,
    10000,
    "náhled se nepřepnul na šířku",
  );
  await el(byText("Uložit video…", "button"));
  // obrázek: výročí osoby se dá vytvořit jen se známým rokem narození
  await (await inModal(By.xpath(".//label[contains(@class, 'seg') and contains(., 'Obrázek')]"))).click();
  await el(byText("Uložit obrázek…", "button"));
  await el(byText("Kopírovat obrázek", "button"));
  await (await inModal(By.xpath(".//label[contains(., 'Výročí')]/input"))).click();
  await el(containing("nemá známý rok narození ani úmrtí"));
  await (await inModal(By.xpath(".//label[contains(@class, 'seg') and contains(., 'Video')]"))).click();
  // okno si pamatuje poslední koncept: zpět na ten, který jde vždy
  await (await inModal(By.xpath(".//label[contains(., 'Rodina v číslech')]/input"))).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await menu("Tisk a export", "Pro sociální sítě…");
  await modal();
  await el(By.css("[aria-modal] canvas"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
