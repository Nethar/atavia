// Formulář pramene: po otevření není nic vybrané, název se skládá živě a šedě, vlastní název
// zůstane, svazek se přidá do názvu, archivy se nabízejí v seznamu, přejmenovaný archiv se nabídne
// i pro ostatní knihy a Další údaje se otevřou samy, jen když v nich něco je.
import { test } from "node:test";
import { assert, By, Key, byText, click, containing, driver, el, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const button = (text) => By.xpath(`.//button[normalize-space(.)=${JSON.stringify(text)}]`);
const title = () => inModal(By.css("input.title"));
const input = (placeholder) => inModal(By.css(`input[placeholder^="${placeholder}"]`));
const isAuto = async () => (await (await title()).getAttribute("class")).split(" ").includes("auto");
const titleIs = async (text) => {
  let shown;
  const same = async () => (shown = await (await title()).getAttribute("value")) === text;
  await driver.wait(same, 5000).catch(() => assert.equal(shown, text));
};
const color = async () => (await title()).getCssValue("color");
/** Nabídnuté archivy (prázdné = seznam je zavřený). */
const options = () =>
  driver.executeScript("return [...document.querySelectorAll('[role=listbox] [role=option] span:first-child')].map((o) => o.textContent)");
const active = () => driver.executeScript("return document.activeElement.tagName");

test("název se skládá sám, vlastní zůstane a vymazaný se vrátí", async () => {
  await newTreeWithPerson();
  await click(byText("Rodokmen", "button"));
  await click(containing("Prameny…", "button"));
  await (await inModal(button("+ Nový pramen"))).click();

  // nic není vybrané, klávesnicí se ale hned pokračuje ve formuláři
  await title();
  assert.equal(await active(), "DIV");
  assert.equal((await driver.findElements(By.css(".chip[aria-pressed='true']"))).length, 0);
  await driver.actions().sendKeys(Key.TAB).perform();
  assert.equal(await driver.executeScript("return !!document.activeElement.closest('.form')"), true);

  await (await inModal(By.xpath(".//button[@aria-pressed and contains(., 'narození')]"))).click();
  await titleIs("Matrika N");
  assert.equal(await isAuto(), true);
  const gray = await color();
  await (await input("od roku")).sendKeys("1860");
  await (await input("do roku")).sendKeys("1904");
  await (await input("např. Mirotice")).sendKeys("Rokytnice");
  await titleIs("Matrika N Rokytnice 1860–1904");

  // klepnutí složený název označí, takže se rovnou přepíše; pak už ho program nemění
  await (await title()).click();
  await driver.actions().sendKeys("Rokytnice stará").perform();
  await titleIs("Rokytnice stará");
  assert.equal(await isAuto(), false);
  assert.notEqual(await color(), gray);
  // vyplněná políčka vlastní název nepřepíše ani nesmaže
  await driver.sleep(600);
  assert.equal(await (await input("od roku")).getAttribute("value"), "1860");
  assert.equal(await (await input("např. Mirotice")).getAttribute("value"), "Rokytnice");
  await (await inModal(By.xpath(".//button[@aria-pressed and contains(., 'oddaní')]"))).click();
  await driver.sleep(300);
  await titleIs("Rokytnice stará");

  // vymazaný název se po opuštění políčka složí znovu
  await (await title()).sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  await titleIs("");
  await driver.actions().sendKeys(Key.TAB).perform();
  await titleIs("Matrika NO Rokytnice 1860–1904");
  assert.equal(await isAuto(), true);

  // svazek se přidá na konec názvu
  await (await input("např. XIX")).sendKeys("XIX");
  await titleIs("Matrika NO Rokytnice 1860–1904, svazek XIX");
  assert.equal(await isAuto(), true);

  // seznam archivů: klepnutím osm českých, psaní ho zúží, napsat jde i jiný; další údaje jsou sbalené
  const archive = await input("vyberte nebo");
  assert.deepEqual(await options(), []);
  await archive.click();
  assert.equal((await options()).length, 8);
  await archive.sendKeys("opav");
  assert.deepEqual(await options(), ["Zemský archiv v Opavě"]);
  await driver.actions().sendKeys(Key.ARROW_DOWN, Key.ENTER).perform();
  assert.equal(await archive.getAttribute("value"), "Zemský archiv v Opavě");
  assert.deepEqual(await options(), []);
  // klepnutí myší archiv vybere a seznam zavře
  await archive.click();
  await click(By.xpath("//*[@role='listbox']//button[contains(., 'Archiv hlavního města Prahy')]"));
  assert.equal(await archive.getAttribute("value"), "Archiv hlavního města Prahy");
  assert.deepEqual(await options(), [], "po výběru myší zůstal seznam otevřený");
  await archive.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  await archive.sendKeys("Farní archiv Rokytnice");
  assert.equal(await (await inModal(By.css("button.more"))).getAttribute("aria-expanded"), "false");
  await (await inModal(By.css("button.more"))).click();
  await (await input("https://…")).sendKeys("https://example.org/matrika");
  await (await inModal(button("Přidat"))).click();
  await el(containing("Z tohoto pramene zatím není žádný zápis."));

  // při úpravě: složený název je dál šedý, vyplněné další údaje jsou vidět, použitý archiv je první
  await (await inModal(button("Upravit"))).click();
  await titleIs("Matrika NO Rokytnice 1860–1904, svazek XIX");
  assert.equal(await isAuto(), true);
  assert.equal(await active(), "DIV");
  assert.equal(await (await inModal(By.css("button.more"))).getAttribute("aria-expanded"), "true");
  await (await input("vyberte nebo")).click();
  assert.equal((await options()).length, 9);
  assert.equal((await options())[0], "Farní archiv Rokytnice");
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  assert.deepEqual(await options(), []);
  await (await inModal(button("Hotovo"))).click();
});

test("svazek z napsaného názvu a přejmenování archivu u všech knih", async () => {
  await (await inModal(button("+ Nový pramen"))).click();
  await (await title()).sendKeys("Matrika Z Rokytnice 1905, kniha IV");
  await driver.wait(async () => (await (await input("např. XIX")).getAttribute("value")) === "IV", 5000, "svazek se z názvu nedoplnil");
  assert.equal(await (await input("např. Mirotice")).getAttribute("value"), "Rokytnice");
  await (await input("vyberte nebo")).sendKeys("Farní archiv Rokytnice");
  await (await inModal(button("Přidat"))).click();

  // jiný archiv u jedné knihy: ostatní se změní, jen když uživatel chce
  // (tlačítko se ukáže, až se nový pramen uloží; stejné má i karta za oknem)
  const edit = async () => (await modal()).findElements(button("Upravit"));
  await driver.wait(async () => (await edit()).length > 0, 10000, "nový pramen se neuložil");
  await (await edit())[0].click();
  const archive = await input("vyberte nebo");
  await archive.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  await archive.sendKeys("Zemský archiv v Opavě");
  await (await inModal(button("Hotovo"))).click();
  await el(containing("je zapsaný ještě u 1 další knihy"));
  const places = () => driver.executeScript("return [...document.querySelectorAll('.list li .muted')].map((x) => x.textContent.split(' · ')[0]).sort()");
  await driver.wait(async () => (await places()).join() === "Farní archiv Rokytnice,Zemský archiv v Opavě", 5000, "archiv se nezměnil jen u jedné knihy");
  await (await inModal(button("Přejmenovat i u nich na „Zemský archiv v Opavě“"))).click();
  await driver.wait(async () => (await places()).join() === "Zemský archiv v Opavě,Zemský archiv v Opavě", 5000, "archiv se nepřejmenoval všude");
  assert.equal((await driver.findElements(By.css(".offer"))).length, 0);
});
