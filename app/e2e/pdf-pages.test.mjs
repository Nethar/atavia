// Náhled stránek v oknech Kalendář na zeď a Formuláře osob.
import { test } from "node:test";
import { assert, By, byText, cardMore, click, driver, el, gone, inModal, Key, menu, modal, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const sources = () => driver.executeScript("return [...document.querySelectorAll('[data-pdf-pages=\"ready\"] img')].filter((i) => i.naturalWidth > 300).map((i) => i.src)");
/** Počká na hotový náhled s jinou první stránkou, než byla, a vrátí obrázky stránek. */
async function drawn(before = []) {
  let pages = [];
  await driver.wait(async () => (pages = await sources()).length > 0 && pages[0] !== before[0], 10000, "náhled stránek");
  return pages;
}
const check = async (text) => (await inModal(By.xpath(`.//label[contains(., '${text}')]/input[@type!='number']`))).click();
const scrollDown = () => driver.executeScript("const b = document.querySelector('[data-pdf-pages]'); b.scrollTop = b.scrollHeight");
const shot = async (name) => {
  if (!process.env.SHOT_DIR) return;
  const { writeFileSync } = await import("node:fs");
  writeFileSync(`${process.env.SHOT_DIR}/${name}.png`, await driver.takeScreenshot(), "base64");
};

test("kalendář na zeď ukazuje stránky", async () => {
  await familyTree();
  await driver.executeScript("localStorage.removeItem('calendarSettings')");
  await menu("Přehledy", "Výročí a kalendář");
  await click(byText("Kalendář na rok", "button"));
  await shot("panel");
  await click(byText("Náhled a tisk…", "button"));
  await modal();
  let pages = await drawn();
  assert.equal(pages.length, 3, "nejdřív se nakreslí jen první tři měsíce");
  await shot("kalendar");
  await scrollDown();
  await driver.wait(async () => (await sources()).length > 3, 10000, "další stránky po posunutí");

  // rok i výběr výročí náhled překreslí
  pages = await drawn();
  const year = await inModal(By.css("input[type=number]"));
  await year.clear();
  await year.sendKeys("2031");
  pages = await drawn(pages);
  await check("výročí úmrtí");
  pages = await drawn(pages);
  // měsíce za sebou se vejdou na méně stránek
  await check("každý měsíc");
  pages = await drawn(pages);
  await scrollDown();
  await driver.sleep(500);
  assert.ok((await sources()).length < 12);

  // Esc zavře jen okno, panel s výročími zůstane
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
  await el(By.css("[data-panel]"));
  await click(By.css("[data-panel] button[aria-label='Zavřít']"));
  await driver.executeScript("localStorage.removeItem('calendarSettings')");
});

test("formuláře osob ukazují stránky", async () => {
  await click(By.xpath("//button[contains(., 'Testovací Jan')]"));
  await cardMore("Formulář (PDF)…");
  await modal();
  let pages = await drawn();
  assert.equal(pages.length, 1);
  await shot("formular");
  await check("Prázdný formulář");
  pages = await drawn(pages);
  assert.equal(pages.length, 1);
  await check("Všechny osoby");
  pages = await drawn(pages);
  assert.ok(pages.length > 1);
  await shot("vsechny");
  // když zadání nikdo nevyhovuje, není co ukázat
  const percent = await inModal(By.css('input[aria-label="Procento vyplněných údajů"]'));
  await percent.clear();
  await percent.sendKeys("1");
  await gone(By.css("[data-pdf-pages]"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
