// Hledat předka online (tlačítko na kartě osoby).
import { test } from "node:test";
import { assert, By, byText, containing, click, driver, el, gone, inModal, Key, modal, newTreeWithPerson, settled, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

/** Vyplní na kartě místo události (sbalenou událost nejdřív rozbalí). */
async function place(kind, name) {
  const editor = "//div[contains(@class,'card-editor')]";
  const summary = await driver.findElements(By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='${kind}']]`));
  if (summary.length) await summary[0].click();
  const row = `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='${kind}']]`;
  const input = await el(By.xpath(`${row}//input[@placeholder='Místo']`));
  await input.clear();
  await input.sendKeys(name, Key.TAB);
  await settled();
}

test("hledat online z karty osoby", async () => {
  await newTreeWithPerson();
  await click(byText("Hledat online", "button"));
  await modal();
  await el(containing("Jan Testovací"));
  // bez jediného místa nejde určit archiv, servery se nabídnou i tak
  await el(containing("Místo narození, sňatku ani úmrtí není vyplněné"));
  await el(byText("FamilySearch", "button"));
  await el(byText("Kde jsme", "button"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("archiv zvlášť pro místo narození a úmrtí", async () => {
  await newTreeWithPerson();
  await place("Narození", "Dukovany");
  await place("Úmrtí", "Vsetín");
  await click(byText("Hledat online", "button"));
  await modal();
  // archivy se načtou až po otevření okna
  await el(byText("Narození – Dukovany", "h5"));
  await inModal(containing("Moravský zemský archiv"));
  await inModal(byText("Úmrtí – Vsetín", "h5"));
  await inModal(containing("Zemský archiv v Opavě"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // stejná obec: jen jeden archiv a okno bez nadpisů míst
  await place("Úmrtí", "Dukovany");
  await click(byText("Hledat online", "button"));
  await modal();
  await el(containing("a v nich narození, zemřelé."));
  assert.equal((await driver.findElements(byText("Otevřít matriky", "button"))).length, 1);
  assert.equal((await driver.findElements(By.css("[aria-modal] h5"))).length, 0);
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("slovenská obec: FamilySearch, maďarský název", async () => {
  await newTreeWithPerson();
  await place("Narození", "Nagyszombat");
  await click(byText("Hledat online", "button"));
  await modal();
  await el(containing("Církevní matriky pro obec Trnava jsou digitalizované na FamilySearch"));
  await inModal(byText("Otevřít matriky", "button"));
  await inModal(byText("Matriky Slovenska", "button"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("polská obec: zábor, Geneteka a snímky knih", async () => {
  await newTreeWithPerson();
  await place("Narození", "Kutno");
  await click(byText("Hledat online", "button"));
  await modal();
  await el(containing("Zápisy pro obec Kutno (powiat kutnowski"));
  await inModal(containing("Obec patřila k ruskému záboru"));
  await inModal(byText("Geneteka: narození", "button"));
  await inModal(byText("Snímky knih", "button"));
  assert.equal((await driver.findElements(byText("Otevřít matriky", "button"))).length, 0);
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("rakouská obec: diecéze na Matricule", async () => {
  await newTreeWithPerson();
  await place("Narození", "Tulln, Niederösterreich");
  await click(byText("Hledat online", "button"));
  await modal();
  await el(containing("vedly do konce roku 1938 fary"));
  await inModal(byText("Diözese St. Pölten", "button"));
  await inModal(byText("Erzdiözese Wien", "button"));
  await inModal(byText("GEDBAS", "button"));
  assert.equal((await driver.findElements(byText("Otevřít matriky", "button"))).length, 0);
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("německá obec: Archion a Matricula", async () => {
  await newTreeWithPerson();
  await place("Narození", "Passau");
  await click(byText("Hledat online", "button"));
  await modal();
  await el(containing("Evangelické knihy má hlavně Archion"));
  await inModal(byText("Archion", "button"));
  await inModal(byText("Bistum Passau", "button"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
