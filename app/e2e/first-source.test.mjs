// První pramen v rodokmenu založený přímo na kartě osoby se připojí k události, i když se
// karta během vyplňování okna zápisu uloží a načte znovu. Syntetická data.
import { test } from "node:test";
import { assert, By, containing, driver, el, Key, newTreeWithPerson, useApp } from "./helpers.mjs";
import { addRecord, chosenSource, field, inTop, newBook, openEvent, openRow, pickSource, press, saveRecord, waitRows, windowsLeft } from "./records.mjs";

useApp({ inlineCard: true });

test("první pramen založený u narození na kartě se k narození připojí", async () => {
  await newTreeWithPerson();
  await openEvent("Narození");
  // rozepsané datum se uloží po opuštění políčka, karta se tedy načte znovu při otevřeném okně
  const date = await el(By.css(".card-editor input.date"));
  await date.sendKeys("3.2.1900", Key.TAB);
  await addRecord();
  await new Promise((r) => setTimeout(r, 1200));
  await (await inTop(By.css("textarea"))).sendKeys("Jan, syn Josefa");
  await newBook("Matrika N Třebíč 1890–1910");
  await (await field("Strana")).sendKeys("fol. 12");
  await saveRecord();
  await waitRows((r) => r.length === 1 && r[0][0] === "Matrika N Třebíč 1890–1910" && r[0][1] === "fol. 12", "zápis u narození chybí");
  // po uložení karty všechno zůstane
  await new Promise((r) => setTimeout(r, 1200));
  await openRow(0);
  assert.equal(await (await field("Strana")).getAttribute("value"), "fol. 12");
  assert.equal(await (await inTop(By.css("textarea"))).getAttribute("value"), "Jan, syn Josefa");
  await press("Zrušit");
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 0, 5000);
});

test("celý popis zápisu vložený do názvu se rozdělí do políček", async () => {
  await addRecord();
  await pickSource("+ Nová kniha");
  const title = await inTop(By.css("input.title"));
  // WebDriver schránku neovládá: text se vloží jako při Ctrl+V
  await driver.executeScript(
    `const i = arguments[0]; i.focus();
     i.dispatchEvent(new ClipboardEvent("paste", { bubbles: true, cancelable: true }));
     i.value = arguments[1]; i.dispatchEvent(new Event("input", { bubbles: true }));`,
    title,
    "Gemeinde Solca 1878, V., Ka II 26, fol. 1, č. 4",
  );
  await inTop(containing("Strana „fol. 1, č. 4“ se doplní do zápisu."));
  assert.equal(await (await field("Signatura")).getAttribute("value"), "Ka II 26");
  const value = async (label) => (await field(label)).getAttribute("value");
  await driver.wait(async () => (await value("Svazek")) === "V", 5000, "svazek se nedoplnil");
  assert.equal(await value("Obce"), "Solca");
  // popis zápisu není název knihy: název se složí a jde dál měnit políčky, konec období chybí
  const NAME = "Matrika N Solca 1878–1899, svazek V";
  assert.equal(await title.getAttribute("value"), "Matrika N Solca 1878, svazek V");
  await (await inTop(By.css('input[placeholder="do roku"]'))).sendKeys("1899");
  await driver.wait(async () => (await title.getAttribute("value")) === NAME, 5000, "název se nesložil znovu");
  await press("Uložit");
  await windowsLeft(1);
  assert.equal(await chosenSource(), NAME);
  assert.equal(await value("Strana"), "fol. 1, č. 4");
  // totéž z prvního řádku textu
  await (await inTop(By.css("textarea"))).sendKeys("Gemeinde Lhota 1880, sign. 12, fol. 7");
  await press("Vyplnit");
  await inTop(By.css("input.title"));
  assert.equal(await value("Název"), "Matrika N Lhota 1880");
  assert.equal(await value("Signatura"), "12");
  await press("Zrušit");
  await press("Zrušit");
});
