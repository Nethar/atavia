// Klikací odkazy v poznámkách, odkaz na mapy.com u místa a řazení seznamu
// podle rodného příjmení (jako v Ancestry 1). Data jsou syntetická.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, modal, newTree, useApp } from "./helpers.mjs";

useApp();

async function addPerson(given, surname, female) {
  await click(byText("+ Osoba", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys(surname);
  await (await inModal(By.xpath(`.//label[contains(., '${female ? "žena" : "muž"}')]/input`))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing(`${given} ${surname}`, "h1"));
}

async function save() {
  const button = await inModal(byText("Zavřít", "button"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' }); arguments[0].click()", button);
  await gone(By.css("[aria-modal]"));
}

/** Přepne „Jména žen“ (po sňatku / rodné příjmení) v nabídce nad seznamem (tlačítko „Příjmení ↑ ▾“). */
async function birthSurnames(on) {
  await click(By.css("button.sort-button"));
  const box = await el(By.xpath(`//label[contains(., '${on ? "Rodné příjmení" : "Příjmení po sňatku"}')]/input`));
  await driver.executeScript("arguments[0].click()", box);
  await click(By.css("button.sort-button"));
}

const listNames = () =>
  driver.executeScript("return [...document.querySelectorAll('ul.people .name')].map((n) => n.textContent.replace(/\\s+/g, ' ').trim())");

test("rodokmen s vdanou ženou", async () => {
  await newTree();
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Eva");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Bílá");
  await (await inModal(By.xpath(".//label[contains(., 'žena')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Eva Bílá", "h1"));
  await addPerson("Marie", "Nováková", true);
  // rodné příjmení Adamová
  await click(byText("Upravit", "button"));
  await modal();
  // u ženy je rodné příjmení vždy pod příjmením, v nabídce Další jméno už není
  const more = await inModal(By.xpath(".//select[option[.='+ Další jméno…']]"));
  const options = await driver.executeScript("return [...arguments[0].options].map((o) => o.text)", more);
  assert.ok(!options.includes("Rodné příjmení"), options.join(", "));
  const born = await inModal(By.css('[data-birth-surname] input[placeholder="Rodné příjmení"]'));
  assert.match(await (await inModal(By.css("[data-birth-surname] .born"))).getText(), /rozená/);
  await born.sendKeys("Adamová");
  // poznámka s odkazem
  const notes = await inModal(By.xpath(".//h3[.='Poznámky']/following-sibling::textarea[1]"));
  await notes.sendKeys("Matrika: https://example.org/matrika/12.", Key.ENTER, "Viz [sčítání](https://example.org/scitani)");
  await save();
});

test("odkazy v poznámkách jsou klikací", async () => {
  // karta se po zavření okna překreslí s malým zpožděním (na Windows delším)
  await el(By.css("p.note a"));
  const links = await driver.executeScript(
    "return [...document.querySelectorAll('p.note a')].map((a) => [a.textContent, a.getAttribute('href')])",
  );
  assert.deepEqual(links, [
    ["https://example.org/matrika/12", "https://example.org/matrika/12"],
    ["sčítání", "https://example.org/scitani"],
  ]);
  // tečka za adresou zůstala textem
  const text = await (await el(By.css("p.note"))).getText();
  assert.ok(text.startsWith("Matrika: https://example.org/matrika/12."), text);
});

test("zobrazení rodného příjmení řadí a ukazuje podle zvoleného příjmení", async () => {
  // rodné příjmení je výchozí
  await driver.wait(async () => (await listNames())[0].startsWith("Adamová"), 5000);
  assert.deepEqual(await listNames(), ["Adamová Marie provd. Nováková", "Bílá Eva"]);
  // seznam podle příjmení má nadpisy skupin
  const groups = await driver.executeScript("return [...document.querySelectorAll('ul.people li.group span:first-child')].map((g) => g.textContent)");
  assert.deepEqual(groups, ["Adamová", "Bílá"]);
  await birthSurnames(false);
  await driver.wait(async () => (await listNames())[0].startsWith("Bílá"), 5000);
  assert.deepEqual(await listNames(), ["Bílá Eva", "Nováková Marie roz. Adamová"]);
  // výslovná volba příjmení po sňatku přežije nové spuštění
  assert.equal(await driver.executeScript("return localStorage.getItem('atavia.nameMode')"), "married");
  await birthSurnames(true);
  await driver.wait(async () => (await listNames())[0].startsWith("Adamová"), 5000);
});
