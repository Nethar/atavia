// „Kde už jsem hledal“ na kartě osoby: kniha z rodokmenu i nová, prohledané roky a výsledek,
// souhrn v přehledu Co mi chybí a osoby u knihy v okně Prameny. Syntetická data.
import { test } from "node:test";
import { assert, By, click, containing, driver, el, gone, Key, menu, newTreeWithPerson, useApp } from "./helpers.mjs";
import { button, inTop, press, setTitle, windowsLeft } from "./records.mjs";

useApp({ inlineCard: true });

const notes = "//section[@data-pane='notes']";
const link = By.css("[data-open-search]");
const log = By.css("[data-search-log]");
const picker = By.css("[data-search-log] [data-source-picker]");
const add = By.xpath(`${notes}//button[normalize-space(.)='+ Přidat knihu']`);
const option = (text) => By.xpath(`//div[@role='listbox']//button[contains(normalize-space(.), ${JSON.stringify(text)})]`);
const count = async (locator) => (await driver.findElements(locator)).length;
const rows = () =>
  driver.executeScript(
    "return [...document.querySelectorAll('[data-search-log] .row:not(.pick)')].map((r) => [r.querySelector('.book').firstChild.textContent, r.querySelector('input').value, r.querySelector('select').value])",
  );
const waitRows = (expected) =>
  driver.wait(async () => JSON.stringify(await rows()) === JSON.stringify(expected), 10000, `řádky mají být ${JSON.stringify(expected)}`);
const saved = () => el(containing("✓ Uloženo"));

async function addNewBook(title) {
  await click(picker);
  await click(option("+ Nová kniha"));
  await el(containing("Nová kniha k hledání", "h2"));
  await setTitle(title);
  await press("Přidat");
  await windowsLeft(0);
}

test("bez zápisu je na kartě jen odkaz a zrušené přidání ho vrátí", async () => {
  await newTreeWithPerson();
  await el(link);
  assert.equal(await count(log), 0);
  await click(link);
  await el(picker);
  assert.equal(await count(link), 0);
  await click(By.css("[data-search-log] .pick [data-row-remove]"));
  await gone(log);
  await el(link);
});

test("nová kniha se přidá jako nenalezeno a kurzor čeká na roky", async () => {
  await click(link);
  await addNewBook("Matrika N Zhoř 1843–1892");
  await waitRows([["Matrika N Zhoř 1843–1892", "", "not_found"]]);
  await driver.wait(() => driver.executeScript("return document.activeElement.matches('[data-extent]')"), 5000, "kurzor má být v rocích");
  await driver.actions().sendKeys("1850–1855", Key.TAB).perform();
  await saved();
});

test("druhá kniha na projití a podruhé tatáž z nabídky", async () => {
  await click(add);
  await addNewBook("Matrika N Telč 1840–1860");
  await waitRows([["Matrika N Zhoř 1843–1892", "1850–1855", "not_found"], ["Matrika N Telč 1840–1860", "", "not_found"]]);
  await click(By.xpath(`(//*[@data-search-log]//select)[2]/option[@value='todo']`));
  await waitRows([["Matrika N Zhoř 1843–1892", "1850–1855", "not_found"], ["Matrika N Telč 1840–1860", "", "todo"]]);
  // kniha bez let se podruhé nepřidá
  await click(add);
  await click(picker);
  assert.equal(await count(option("Dokument")), 0, "dokument se tu nenabízí");
  await click(option("Telč"));
  await el(add);
  assert.equal((await rows()).length, 2);
  await driver.actions().sendKeys(Key.TAB).perform();
  await saved();
});

test("vložený popis známé knihy ji přidá i se stranou", async () => {
  await click(add);
  await driver.executeScript(
    `const i = arguments[0]; i.focus();
     const dt = new DataTransfer(); dt.setData("text/plain", arguments[1]);
     i.dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));
     i.value = arguments[1]; i.dispatchEvent(new Event("input", { bubbles: true }));`,
    await el(picker),
    "Matrika N Zhoř 1843–1892, fol. 12",
  );
  await driver.wait(async () => (await rows()).length === 3, 10000, "kniha se má přidat");
  assert.deepEqual((await rows())[2], ["Matrika N Zhoř 1843–1892", "fol. 12", "not_found"]);
  await click(By.xpath("(//*[@data-search-log]//button[@data-row-remove])[3]"));
  await driver.wait(async () => (await rows()).length === 2, 5000);
  await saved();
});

test("Co mi chybí ukáže, kolik knih je prohledaných a kolik zbývá", async () => {
  await driver.sleep(1200);
  await menu("Přehledy", "Co mi chybí");
  await el(containing("Prohledáno: 1 kniha, zbývá: 1"));
  // prohledaná kniha není pramen osoby
  await el(containing("Bez pramene (1)", "option"));
  await click(By.xpath("//button[normalize-space(.)='Zavřít']"));
});

test("okno Prameny ukáže u knihy, kvůli komu se procházela", async () => {
  await menu("Rodokmen", "Prameny…");
  await (await inTop(By.xpath(".//ul//button[contains(normalize-space(.), 'Telč')]"))).click();
  await inTop(containing("Hledalo se v ní kvůli osobám", "h4"));
  await inTop(By.xpath(".//*[contains(@class,'searched')]//*[contains(normalize-space(.), 'ještě projít')]"));
  await (await inTop(button("Zavřít"))).click();
  await windowsLeft(0);
});

test("odebrání knihy a Zpět", async () => {
  await click(By.xpath("(//*[@data-search-log]//button[@data-row-remove])[2]"));
  await waitRows([["Matrika N Zhoř 1843–1892", "1850–1855", "not_found"]]);
  await saved();
  await driver.sleep(1200);
  await menu("Úpravy", "Zpět");
  await waitRows([["Matrika N Zhoř 1843–1892", "1850–1855", "not_found"], ["Matrika N Telč 1840–1860", "", "todo"]]);
});
