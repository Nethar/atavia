// Nápověda (F1 podle otevřeného okna) a Tip dne v nabídce Nápověda.
import { test } from "node:test";
import { assert, byText, click, containing, driver, el, gone, inModal, newTreeWithPerson, newEmptyTree, By, Key, useApp, menu } from "./helpers.mjs";

useApp();

const HELP = "https://atavia.nethar.cz/napoveda.html";

/** Adresy, které by program otevřel v prohlížeči (testy prohlížeč neotevírají).
 *  Počká, až program nějakou otevře: okna funkcí se načítají až při prvním otevření,
 *  takže položka nabídky „Nápověda“ otevře adresu o chvilku později. */
async function opened() {
  await driver
    .wait(() => driver.executeScript("return window.__helpOpened.length > 0"), 5000)
    .catch(() => {});
  return driver.executeScript("return window.__helpOpened.splice(0)");
}

async function pressF1() {
  await driver.actions().sendKeys(Key.F1).perform();
}

test("F1 otevře nápovědu k aktuálnímu oknu a Tip dne jde vypnout", async () => {
  await newTreeWithPerson();
  await driver.executeScript("window.__helpOpened = []");

  await pressF1();
  assert.deepEqual(await opened(), [`${HELP}#karta`]);

  await click(byText("Upravit", "button"));
  await el(By.css("[aria-modal]"));
  await pressF1();
  assert.deepEqual(await opened(), [`${HELP}#upravy`]);
  await (await inModal(By.css('button[aria-label="Zavřít"]'))).click();
  await gone(By.css("[aria-modal]"));

  // přehled v levém sloupci (není to okno) má vlastní kapitolu
  await menu("Úpravy", "Podrobné hledání…");
  await el(By.css("[data-panel]"));
  await pressF1();
  assert.deepEqual(await opened(), [`${HELP}#hledani`]);
  await click(By.css("[data-panel] button[aria-label='Zavřít']"));
  await gone(By.css("[data-panel]"));

  // strom a ručně upravený strom (Moje stromy) mají každý svou kapitolu
  await click(By.css("[data-view=tree]"));
  // druh stromu (i vějíř) si program pamatuje z předchozích testů, čeká se jen na záložku
  await el(By.css("[data-view=tree].on"));
  await el(By.css("button.my-trees"));
  await pressF1();
  assert.deepEqual(await opened(), [`${HELP}#stromy`]);
  await newEmptyTree("Ukázka");
  await pressF1();
  assert.deepEqual(await opened(), [`${HELP}#zobrazeni`]);
  await click(By.css("[data-view=card]"));

  await menu("Nápověda", "Nápověda (F1)");
  assert.deepEqual(await opened(), [HELP]);

  // Tip dne: první je návod krok za krokem s tlačítkem, dál listování a vypnutí při spuštění
  await driver.executeScript("localStorage.removeItem('tipIndex')");
  await menu("Nápověda", "Tip dne…");
  await (await inModal(byText("Otevřít návod", "button"))).click();
  assert.deepEqual(await opened(), [`${HELP}#navod-matriky`]);
  const counter = await el(containing("Tip ", "p"));
  const first = await counter.getText();
  await (await inModal(byText("Další tip →", "button"))).click();
  await gone(byText("Otevřít návod", "button"));
  assert.notEqual(await (await el(containing("Tip ", "p"))).getText(), first);
  const box = await inModal(By.xpath(".//label[contains(., 'Zobrazovat tipy při spuštění')]/input"));
  assert.equal(await box.isSelected(), true);
  await box.click();
  assert.equal(await driver.executeScript("return localStorage.getItem('tipsAtStart')"), "false");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.executeScript("localStorage.removeItem('tipsAtStart')");
});

test("F1 najde kapitolu nápovědy i v jiném jazyce", async () => {
  await driver.executeScript("window.__helpOpened = []");
  await click(By.css("button[title='Nastavení']"));
  await click(By.css("#settings-language option[value='en']"));
  await el(byText("Settings", "h2"));
  await pressF1();
  assert.deepEqual(await opened(), ["https://atavia.nethar.cz/en/napoveda.html#nastaveni"]);
  // slovenský program otevře slovenskou nápovědu
  await click(By.css("#settings-language option[value='sk']"));
  await el(byText("Nastavenia", "h2"));
  await pressF1();
  assert.deepEqual(await opened(), ["https://atavia.nethar.cz/sk/napoveda.html#nastaveni"]);
  // a polský polskou
  await click(By.css("#settings-language option[value='pl']"));
  await el(byText("Ustawienia", "h2"));
  await pressF1();
  assert.deepEqual(await opened(), ["https://atavia.nethar.cz/pl/napoveda.html#nastaveni"]);
  // a německý německou
  await click(By.css("#settings-language option[value='de']"));
  await el(byText("Einstellungen", "h2"));
  await pressF1();
  assert.deepEqual(await opened(), ["https://atavia.nethar.cz/de/napoveda.html#nastaveni"]);
  // francouzský anglickou, francouzsky web není
  await click(By.css("#settings-language option[value='fr']"));
  await el(byText("Préférences", "h2"));
  await pressF1();
  assert.deepEqual(await opened(), ["https://atavia.nethar.cz/en/napoveda.html#nastaveni"]);
  // čeština zpět, další soubory testů začínají česky (jazyk se uloží zavřením okna)
  await click(By.css("#settings-language option[value='cs']"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(byText("Soubor", "button"));
});
