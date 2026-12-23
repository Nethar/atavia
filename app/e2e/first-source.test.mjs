// První pramen v rodokmenu založený přímo na kartě osoby se připojí k události, i když se
// karta během vyplňování okna zápisu uloží a načte znovu. Syntetická data.
import { test } from "node:test";
import { assert, By, driver, el, Key, newTreeWithPerson, useApp } from "./helpers.mjs";
import { addRecord, field, inTop, newBook, openEvent, openRow, press, saveRecord, waitRows } from "./records.mjs";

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
