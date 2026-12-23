// Jednotné ovládání: nová osoba rovnou na kartě, nabídka na pravém tlačítku u osoby,
// Zpět v nabídce Rodokmen a mazání bez dotazu s tlačítkem Zpět v oznámení. Syntetická data.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, Key, menu, newTreeWithPerson, useApp, addWoman, settled } from "./helpers.mjs";

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
const listItem = (name) => By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.), ${JSON.stringify(name)})]`);

async function personMenu(name, item) {
  await driver.actions().contextClick(await el(listItem(name))).perform();
  await click(By.xpath(`//div[@role='menu']/button[normalize-space(.)=${JSON.stringify(item)}]`));
}

test("nová osoba se založí rovnou a jméno se píše do karty", async () => {
  await newTreeWithPerson();
  await addWoman();
  await driver.wait(
    async () => (await driver.switchTo().activeElement().getAttribute("placeholder")) === "Jméno",
    5000,
    "kurzor není ve jméně nové osoby",
  );
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0, "bez okna s tlačítkem Přidat");
  await driver.switchTo().activeElement().sendKeys("Marie", Key.TAB);
  await (await el(By.xpath(`${editor}//input[@placeholder='Příjmení']`))).sendKeys("Zkušební", Key.TAB);
  await el(containing("Marie Zkušební", "h1"));
  await el(listItem("Zkušební Marie"));
});

test("pravé tlačítko u osoby v seznamu: strom a přidání příbuzného", async () => {
  await personMenu("Testovací Jan", "Ukázat ve stromu");
  await el(By.xpath("//button[contains(@class,'on')][normalize-space(.)='Strom']"));
  await personMenu("Zkušební Marie", "Přidat rodiče");
  await el(By.xpath("//*[@aria-modal]//h2[contains(., 'otce')]"));
  await click(By.xpath("//*[@aria-modal]//button[normalize-space(.)='Zrušit']"));
  await gone(By.css("[aria-modal]"));
  await el(containing("Marie Zkušební", "h1"));
});

test("Zpět je i v nabídce Rodokmen", async () => {
  // předchozí test se vrátil ze stromu na kartu; pole se smí psát, až se karta vykreslí celá
  await settled();
  const name = await el(By.xpath(`${editor}//input[@placeholder='Jméno']`));
  await name.sendKeys(Key.END, "na", Key.TAB);
  await el(containing("Mariena Zkušební", "h1"));
  await menu("Úpravy", "Zpět");
  await el(containing("Marie Zkušební", "h1"));
});

test("smazání osoby se neptá a jde vrátit z oznámení", async () => {
  await personMenu("Zkušební Marie", "Smazat osobu");
  await gone(listItem("Zkušební Marie"));
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0, "bez dotazu");
  await el(By.xpath("//div[contains(@class,'toast')][contains(., 'Smazáno: Marie Zkušební')]"));
  await click(By.xpath("//div[contains(@class,'toast')]//button[normalize-space(.)='Zpět']"));
  await el(listItem("Zkušební Marie"));
});

test("po smazání se vrátí naposledy zobrazená osoba a šipka zpět nevede na prázdnou kartu", async () => {
  await addWoman();
  await driver.wait(
    async () => (await driver.switchTo().activeElement().getAttribute("placeholder")) === "Jméno",
    5000,
    "kurzor není ve jméně nové osoby",
  );
  await driver.switchTo().activeElement().sendKeys("eva", Key.TAB);
  await el(containing("eva", "h1"));
  await settled();
  for (const name of ["Testovací Jan", "eva", "Zkušební Marie"]) {
    await click(listItem(name));
    await el(containing(name.split(" ").at(-1), "h1"));
  }
  // Smazaná osoba byla v historii před Marií i těsně před smazáním
  await personMenu("eva", "Smazat osobu");
  await gone(listItem("eva"));
  await el(containing("Marie Zkušební", "h1"));
  await click(By.css("[data-path-bar] button.glyph"));
  await el(containing("Jan Testovací", "h1"));
});
