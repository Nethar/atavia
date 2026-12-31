// Karta osoby a ovládání: období (bydliště …) s pořadím a hlavní položkou,
// názvy vlastních údajů, uložení poznámek do souboru, ovládání seznamu osob
// klávesnicí a nastavitelná šířka seznamu. Vše se syntetickými daty.
import { test } from "node:test";
import { existsSync, readFileSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, modal, useApp, newTree } from "./helpers.mjs";

useApp();

async function addPerson(button, given, surname) {
  await click(byText(button, "button"));
  await modal();
  const g = await inModal(By.css('input[placeholder="Jméno"]'));
  await g.clear();
  await g.sendKeys(given);
  const s = await inModal(By.css('input[placeholder="Příjmení"]'));
  await s.clear();
  await s.sendKeys(surname);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

/** Klik na tlačítko v okně; když ho zakrývá oznámení dole v okně, klikne se skriptem. */
async function press(button) {
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", button);
  try {
    await button.click();
  } catch (e) {
    if (e.name !== "ElementClickInterceptedError") throw e;
    await driver.executeScript("arguments[0].click()", button);
  }
}

async function edit() {
  await click(byText("Upravit", "button"));
  await modal();
}

async function saveEdit() {
  await press(await inModal(byText("Zavřít", "button")));
  await gone(By.css("[aria-modal]"));
}

test("rodokmen se třemi osobami", async () => {
  await newTree();
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Ludmila");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Bydlíková");
  await (await inModal(By.xpath(".//label[contains(., 'žena')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Ludmila Bydlíková", "h1"));
  await addPerson("+ Přidat otce", "Adam", "Cibulka");
  await addPerson("+ Přidat matku", "Eva", "Dýňová");
  await el(containing("3 z 3 osob"));
  // výzva k heslu (otevření posledního rodokmenu po spuštění) s novým rodokmenem zmizí
  assert.equal((await driver.findElements(By.css("form.password"))).length, 0);
});

test("bydliště: pořadí a hlavní položka", async () => {
  await click(containing("Bydlíková Ludmila", "button"));
  await el(containing("Ludmila Bydlíková", "h1"));
  await edit();
  const section = await inModal(By.css('.periods[data-kind="residence"]'));
  for (const [place, from] of [["Praha", "2000"], ["Brno", "1990"]]) {
    await (await section.findElement(byText("+ Přidat", "button"))).click();
    const rows = await section.findElements(By.css(".row:not(.second)"));
    await (await rows[rows.length - 1].findElement(By.css("input.main"))).sendKeys(place);
    const dates = await section.findElements(By.css(".row.dates"));
    await (await dates[dates.length - 1].findElement(By.css('input[aria-label="Datum"]'))).sendKeys(from);
  }
  // za vyplněným místem je špendlík na mapu (u obou bydlišť)
  assert.equal((await section.findElements(By.css("button.pin"))).length, 2);
  // Brno nahoru, hlavní bude Praha (druhá)
  let rows = await section.findElements(By.css(".row:not(.second)"));
  await (await section.findElements(By.css('button[title="Posunout výš"]')))[1].click();
  rows = await section.findElements(By.css(".row:not(.second)"));
  assert.equal(await (await rows[0].findElement(By.css("input.main"))).getAttribute("value"), "Brno");
  await (await rows[1].findElement(By.css('button[aria-label="Hlavní"]'))).click();
  await saveEdit();

  // karta se po uložení překreslí až po odpovědi jádra; počkat na obě bydliště
  const readPlaces = () =>
    driver.executeScript(
      "return [...document.querySelectorAll('dl.events dt')].filter((d) => d.textContent.trim() === 'Bydliště').map((d) => d.nextElementSibling.textContent.trim())",
    );
  await driver.wait(async () => (await readPlaces()).length === 2, 10000).catch(() => null);
  const places = await readPlaces();
  assert.equal(places.length, 2);
  assert.match(places[0], /Brno/);
  // jedno datum zůstane jedním datem (ne „od 1990“)
  assert.match(places[0], /1990/);
  assert.doesNotMatch(places[0], /od 1990/);
  assert.match(places[1], /Praha.*hlavní/);
  assert.doesNotMatch(places[0], /hlavní/);

  // formulář si pořadí i hlavní položku pamatuje
  await edit();
  rows = await (await inModal(By.css('.periods[data-kind="residence"]'))).findElements(By.css(".row:not(.second)"));
  let dates = await (await inModal(By.css('.periods[data-kind="residence"]'))).findElements(By.css(".row.dates"));
  assert.equal(await (await dates[0].findElement(By.css('input[aria-label="Datum"]'))).getAttribute("value"), "1990");
  assert.equal(await (await rows[1].findElement(By.css('button[aria-label="Hlavní"]'))).getAttribute("aria-pressed"), "true");

  // tlačítko „od–do“ rozdělí datum na začátek a konec období
  await (await dates[1].findElement(By.xpath('.//button[normalize-space(.)="od–do"]'))).click();
  const row = (await (await inModal(By.css('.periods[data-kind="residence"]'))).findElements(By.css(".row.dates")))[1];
  assert.equal(await (await row.findElement(By.css('input[aria-label="Od"]'))).getAttribute("value"), "2000");
  await (await row.findElement(By.css('input[aria-label="Do"]'))).sendKeys("2010");
  await saveEdit();
  await driver.wait(async () => (await readPlaces()).some((p) => /2000 – 2010/.test(p)), 10000).catch(() => null);
  assert.match((await readPlaces())[1], /2000 – 2010, Praha/);
});

test("povolání: poznámka odkazem „+ poznámka“ a našeptávač jen s názvem", async () => {
  await edit();
  const section = await inModal(By.css('.periods[data-kind="occupation"]'));
  await (await section.findElement(By.xpath('.//button[normalize-space(.)="+ Přidat"]'))).click();
  // bez názvu by se z poznámky stal název, proto se odkaz ukáže až s ním
  assert.equal((await section.findElements(By.css("[data-add-note]"))).length, 0);
  await (await section.findElement(By.css("input.main"))).sendKeys("kovář");
  await press(await section.findElement(By.css("[data-add-note]")));
  const note = await section.findElement(By.css("[data-note] textarea"));
  assert.ok(await driver.executeScript("return document.activeElement === arguments[0]", note));
  await driver.actions().sendKeys("vyučen u otce", Key.ENTER, "mistr").perform();
  await saveEdit();

  await driver.wait(async () => /kovář · vyučen u otce · mistr/.test(await (await el(By.css("dl.events"))).getText()), 10000);
  const offered = await driver.executeScript("return [...document.querySelectorAll('#sg-desc-occupation option')].map((o) => o.value)");
  assert.deepEqual(offered, ["kovář"]);

  await edit();
  const again = await inModal(By.css('.periods[data-kind="occupation"]'));
  assert.equal(await (await again.findElement(By.css("input.main"))).getAttribute("value"), "kovář");
  assert.equal(await (await again.findElement(By.css("[data-note] textarea"))).getAttribute("value"), "vyučen u otce\nmistr");
  assert.equal((await again.findElements(By.css("[data-add-note]"))).length, 0);
  await saveEdit();
});

test("název vlastního údaje", async () => {
  await edit();
  const select = await inModal(By.xpath(".//select[option[.='+ Přidat údaj…']]"));
  // výběr položky přes skript: klik na <option> WebKitWebDriver neumí spolehlivě
  await driver.executeScript(
    "arguments[0].value = 'custom1'; arguments[0].dispatchEvent(new Event('change', { bubbles: true }));",
    select,
  );
  const row = await inModal(By.xpath(".//div[contains(@class,'attr')][.//span[contains(., 'Vlastní údaj 1')]]"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", row);
  await (await row.findElement(By.css("input"))).sendKeys("172 cm");
  await (await row.findElement(By.css('button[title="Pojmenovat vlastní údaj"]'))).click();
  const name = await el(By.css("#custom-label-1"));
  await name.sendKeys("Výška");
  const dialogs = await driver.findElements(By.css("[aria-modal]"));
  await (await dialogs[dialogs.length - 1].findElement(byText("Zavřít", "button"))).click();
  await driver.wait(async () => (await driver.findElements(By.css("#custom-label-1"))).length === 0, 5000);
  await el(containing("Výška", "span"));
  await saveEdit();
  await el(byText("Výška", "dt"));
  await el(containing("172 cm", "dd"));
});

test("poznámky do souboru", async () => {
  await edit();
  const notes = await inModal(By.xpath(".//h3[.='Poznámky']/following-sibling::textarea[1]"));
  await notes.sendKeys("První řádek poznámky", Key.ENTER, "druhý řádek");
  await saveEdit();
  const file = path.join(os.tmpdir(), `atavia-e2e-poznamky-${process.pid}.txt`);
  rmSync(file, { force: true });
  await driver.executeScript(`window.__saveTextPick = () => ${JSON.stringify(file)};`);
  await click(By.xpath("//h2[contains(., 'Poznámky')]//button[contains(., 'Uložit do souboru')]"));
  await driver.wait(() => existsSync(file), 5000);
  assert.equal(readFileSync(file, "utf8"), "První řádek poznámky\ndruhý řádek");
  rmSync(file, { force: true });
  await driver.executeScript("delete window.__saveTextPick;");
});

test("seznam osob klávesnicí", async () => {
  const active = () =>
    driver.executeScript("return document.querySelector('ul.people button.active .name')?.textContent.trim()");
  const focusedActive = () =>
    driver.executeScript("return document.activeElement?.classList.contains('active') && document.activeElement.dataset.id !== undefined");
  await click(containing("Cibulka Adam", "button"));
  await driver.wait(async () => (await active())?.startsWith("Cibulka"), 5000);
  const send = async (...keys) => {
    await driver.switchTo().activeElement().sendKeys(...keys);
  };
  await send(Key.ARROW_DOWN);
  await driver.wait(async () => (await active())?.startsWith("Bydlíková") === false && (await active())?.startsWith("Dýňová"), 5000);
  await send(Key.HOME);
  await driver.wait(async () => (await active())?.startsWith("Bydlíková"), 5000);
  await send(Key.END);
  await driver.wait(async () => (await active())?.startsWith("Dýňová"), 5000);
  await send(Key.ARROW_UP);
  await driver.wait(async () => (await active())?.startsWith("Cibulka"), 5000);
  await send(Key.PAGE_DOWN);
  await driver.wait(async () => (await active())?.startsWith("Dýňová"), 5000);
  // napsáním začátku jména
  await send("b");
  await driver.wait(async () => (await active())?.startsWith("Bydlíková"), 5000);
  assert.equal(await focusedActive(), true, "kurzor zůstává ve seznamu");
  // z hledání šipkou dolů do seznamu
  await click(By.css("input.search"));
  await driver.switchTo().activeElement().sendKeys(Key.ARROW_DOWN);
  assert.equal(await focusedActive(), true);
  await el(containing("Ludmila Bydlíková", "h1"));
  // Safari na Macu kliknuté tlačítko nezaměří (stejně jako klik ze skriptu):
  // šipky musí i tak vybírat osoby, ne posouvat seznam
  await driver.executeScript(
    "document.activeElement?.blur(); [...document.querySelectorAll('ul.people button[data-id]')].find((b) => b.textContent.includes('Cibulka')).click();",
  );
  await driver.wait(async () => (await active())?.startsWith("Cibulka"), 5000);
  assert.equal(await focusedActive(), true, "kliknutá osoba má fokus");
  await send(Key.ARROW_DOWN);
  await driver.wait(async () => (await active())?.startsWith("Dýňová"), 5000);
});

test("šířka seznamu osob", async () => {
  const width = () => driver.executeScript("return Math.round(parseFloat(document.querySelector('aside').style.width))");
  // výchozí šířka; v menším okně se sama zúží (listWidthFor)
  const usual = await driver.executeScript("return Math.round(Math.max(286, Math.min(352, innerWidth - document.querySelector('[data-side-bar]').offsetWidth - 905)))");
  const splitter = await el(By.css('[role="separator"][aria-label="Šířka seznamu osob"]'));
  // šířka se pamatuje i z minulého spuštění: nejdřív výchozí (dvojklik)
  await driver.actions().doubleClick(splitter).perform();
  await driver.wait(async () => (await width()) === usual, 5000, "výchozí šířka po dvojkliku");
  const before = await width();
  await driver.actions().move({ origin: splitter }).press().move({ origin: splitter, x: 120, y: 0 }).release().perform();
  await driver.wait(async () => (await width()) >= before + 100, 5000, "šířka po tažení");
  const dragged = await width();
  // šipkou po krocích
  await splitter.sendKeys(Key.ARROW_LEFT);
  await driver.wait(async () => Math.abs((await width()) - (dragged - 10)) <= 1, 5000);
  const saved = await driver.executeScript("return JSON.parse(localStorage.getItem('layout')).listWidth");
  assert.ok(Math.abs(saved - (dragged - 10)) <= 1, `uložená šířka ${saved}`);
  // dvojklik vrátí výchozí šířku
  await driver.actions().doubleClick(splitter).perform();
  await driver.wait(async () => (await width()) === usual, 5000);
});
