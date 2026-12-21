// Mini strom v záhlaví karty (rodiče, partneři, děti) a pruh s cestou pod ním.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

/** Přidá k zobrazené osobě příbuzného tlačítkem na kartě. */
async function addRelative(button, given) {
  await click(byText(button, "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

test("mini strom ukazuje rodiče a děti a vede na jejich kartu", async () => {
  await newTreeWithPerson();
  await addRelative("+ Přidat otce", "Josef");
  await addRelative("+ Přidat dítě", "Karel");
  await el(By.xpath("//*[@data-mini='parent'][contains(., 'Josef')]"));
  await el(By.xpath("//*[@data-mini='me'][contains(., 'Jan')]"));
  // bublina ukáže celé jméno (i když se do čipu nevejde) a pod ním „Přejít na kartu osoby“
  const father = await el(By.xpath("//*[@data-mini='parent'][contains(., 'Josef')]"));
  assert.match(await father.getAttribute("title"), /^Josef Testovací\n(.|\n)*Přejít na kartu osoby$/);
  const chip = await el(By.xpath("//section[contains(@class,'parents')]//button[contains(@class,'chip')][contains(., 'Josef')]"));
  assert.match(await chip.getAttribute("title"), /^Josef Testovací\n(.|\n)*Přejít na kartu osoby$/);
  await click(By.xpath("//*[@data-mini='child'][contains(., 'Karel')]"));
  await el(containing("Karel", "h1"));
  // u Karla je Jan rodič
  await el(By.xpath("//*[@data-mini='parent'][contains(., 'Jan')]"));
});

test("pruh s cestou vrátí na předchozí kartu", async () => {
  // z předchozího testu je otevřená karta Karla, přišli jsme od Jana
  const crumb = await el(By.xpath("//*[@data-path-bar]//button[@data-crumb][contains(., 'Jan')]"));
  const bar = await (await el(By.css("[data-path-bar]"))).getText();
  assert.match(bar, /\((syn|dcera|dítě)\)/);
  await crumb.click();
  await el(containing("Jan Testovací", "h1"));
});

test("mini strom jde vypnout v Nastavení", async () => {
  await driver.executeScript("localStorage.setItem('cardMiniTree', '0'); window.dispatchEvent(new StorageEvent('storage', { key: 'cardMiniTree' }))");
  await gone(By.css("[data-mini-tree]"));
  await gone(By.css("[data-path-bar]"));
  await driver.executeScript("localStorage.removeItem('cardMiniTree'); window.dispatchEvent(new StorageEvent('storage', { key: 'cardMiniTree' }))");
  await el(By.css("[data-mini-tree]"));
});
