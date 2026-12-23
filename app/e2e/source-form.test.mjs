// Formulář pramene: po otevření není nic vybrané, název se skládá živě a šedě, vlastní název
// zůstane, archivy se napovídají a Další údaje se otevřou samy, jen když v nich něco je.
import { test } from "node:test";
import { assert, By, Key, byText, click, containing, driver, el, inModal, newTreeWithPerson, useApp } from "./helpers.mjs";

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

  // nabídka archivů: osm českých, další údaje jsou sbalené
  const archives = await driver.executeScript(
    "return [...document.querySelector('input[placeholder^=\"vyberte nebo\"]').list.options].map((o) => o.value)",
  );
  assert.equal(archives.length, 8);
  assert.ok(archives.includes("Zemský archiv v Opavě"));
  await (await input("vyberte nebo")).sendKeys("Farní archiv Rokytnice");
  assert.equal(await (await inModal(By.css("button.more"))).getAttribute("aria-expanded"), "false");
  await (await inModal(By.css("button.more"))).click();
  await (await input("https://…")).sendKeys("https://example.org/matrika");
  await (await inModal(button("Přidat"))).click();
  await el(containing("Z tohoto pramene zatím není žádný zápis."));

  // při úpravě: složený název je dál šedý, vyplněné další údaje jsou vidět, použitý archiv je první
  await (await inModal(button("Upravit"))).click();
  await titleIs("Matrika NO Rokytnice 1860–1904");
  assert.equal(await isAuto(), true);
  assert.equal(await active(), "DIV");
  assert.equal(await (await inModal(By.css("button.more"))).getAttribute("aria-expanded"), "true");
  assert.equal(
    await driver.executeScript("return document.querySelector('input[placeholder^=\"vyberte nebo\"]').list.options[0].value"),
    "Farní archiv Rokytnice",
  );
});
