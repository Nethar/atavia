// Export tabulky: nabídka Export → Tabulka, volba sloupců a náhled.
import { test } from "node:test";
import { assert, byText, click, el, gone, inModal, newTreeWithPerson, By, useApp, menu } from "./helpers.mjs";

useApp();

test("Náhled tabulky a volba sloupců", async () => {
  await newTreeWithPerson();
  await menu("Tisk a export", "Tabulka (Excel, CSV)…");
  // náhled obsahuje osobu a výchozí sloupce
  await el(By.xpath("//td[normalize-space(.)='Testovací']"));
  await el(By.xpath("//th[normalize-space(.)='Povolání']"));
  await el(By.xpath("//td[normalize-space(.)='muž']"));

  // vypnutý sloupec z náhledu zmizí
  await (await inModal(By.xpath(".//label[normalize-space(.)='Povolání']/input"))).click();
  await gone(By.xpath("//th[normalize-space(.)='Povolání']"));

  // přidaný sloupec se objeví
  await (await inModal(By.xpath(".//label[normalize-space(.)='Žije']/input"))).click();
  await el(By.xpath("//th[normalize-space(.)='Žije']"));

  // lidé u událostí jsou v nabídce, ale bez zaškrtnutí v tabulce nejsou
  await gone(By.xpath("//th[normalize-space(.)='Křtil']"));
  await (await inModal(By.xpath(".//label[normalize-space(.)='Křtil']/input"))).click();
  await el(By.xpath("//th[normalize-space(.)='Křtil']"));

  // CSV nabízí oddělovač
  const format = await inModal(By.xpath(".//label[contains(., 'Formát')]/select"));
  await format.sendKeys("CSV");
  const delimiter = await inModal(By.xpath(".//label[contains(., 'Oddělovač')]/select"));
  // oddělovače jako v Ancestry 1 (mezera, tabulátor) i pro Excel (středník, čárka)
  const options = await delimiter.findElements(By.css("option"));
  assert.deepEqual(await Promise.all(options.map((o) => o.getText())), ["středník (Excel v češtině)", "čárka", "tabulátor", "mezera"]);

  const note = await (await el(By.css(".preview .note"))).getText();
  assert.match(note, /celkem 1 osoba/);

  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
