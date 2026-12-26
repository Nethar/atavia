// Životopis osoby (tlačítko na kartě) a kniha rodu (nabídka Export).
import assert from "node:assert/strict";
import { test } from "node:test";
import { By, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp, menu } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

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

test("kniha předků s čísly podle Kekuleho", async () => {
  await familyTree();
  await click(containing("Testovací Jan", "button"));
  await el(containing("Jan Testovací", "h1"));
  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  // výchozí je kniha potomků
  await el(containing("V knize bude 1 osoba."));
  await (await inModal(By.xpath(".//label[normalize-space(.)='Předci']/input"))).click();
  await el(containing("Čísla jsou podle Kekuleho"));
  await el(containing("V knize budou 2 osoby."));
  await (await inModal(By.xpath(".//label[contains(., 'Předci i potomci')]/input"))).click();
  await el(containing("počet generací platí na každou stranu"));
  await el(containing("V knize budou 2 osoby."));
  // snímky pramenů jsou jen na přání a volba se pamatuje
  const scans = () => inModal(By.xpath(".//label[normalize-space(.)='Snímky pramenů s přepisem']/input"));
  assert.equal(await (await scans()).isSelected(), false);
  await (await scans()).click();
  // z víc fotek zápisu se tiskne jedna, všechny jen na přání
  const all = () => inModal(By.xpath(".//label[normalize-space(.)='všechny fotky zápisu']/input"));
  assert.equal(await (await all()).isSelected(), false);
  await (await all()).click();
  // portréty a další fotografie se volí zvlášť
  const portraits = () => inModal(By.xpath(".//label[normalize-space(.)='Portréty']/input"));
  const photos = () => inModal(By.xpath(".//label[normalize-space(.)='Další fotografie']/input"));
  assert.equal(await (await portraits()).isSelected(), true);
  await (await photos()).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  assert.equal(await (await scans()).isSelected(), true);
  assert.equal(await (await all()).isSelected(), true);
  assert.equal(await (await portraits()).isSelected(), true);
  assert.equal(await (await photos()).isSelected(), false);
  await (await photos()).click();
  await (await all()).click();
  await (await scans()).click();
  // volba se pamatuje; vrátit potomky, aby další okna začínala výchozím stavem
  await (await inModal(By.xpath(".//label[normalize-space(.)='Potomci']/input"))).click();
  await el(containing("V knize bude 1 osoba."));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // volba z verzí, kde byla pro portréty i fotografie společná, platí pro obojí
  await driver.executeScript(`const o = JSON.parse(localStorage.getItem("biography"));
    delete o.portraits; o.photos = false; localStorage.setItem("biography", JSON.stringify(o));`);
  await menu("Tisk a export", "Kniha rodu (PDF)…");
  await modal();
  assert.equal(await (await portraits()).isSelected(), false);
  assert.equal(await (await photos()).isSelected(), false);
  await (await portraits()).click();
  await (await photos()).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
