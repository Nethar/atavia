// Přehledy → Seznam osob po generacích: hledání, řazení záhlavím, sloupce; tisk a Excel vezmou to,
// co je vidět. Syntetická data.
import { test } from "node:test";
import { assert, By, click, driver, el, gone, inModal, Key, useApp } from "./helpers.mjs";
import { familyTree, openTool } from "./search-data.mjs";

useApp();

const open = () => openTool("Seznam osob po generacích", "Přehledy");
const texts = (selector) =>
  driver.executeScript("return [...document.querySelectorAll('[aria-modal] ' + arguments[0])].map((n) => n.textContent.replace(/\\s+/g, ' ').trim())", selector);
const names = () => texts("button.person");
const waitNames = async (...expected) => {
  await driver.wait(async () => JSON.stringify(await names()) === JSON.stringify(expected), 5000).catch(() => {});
  assert.deepEqual(await names(), expected);
};
const sortBy = (key) => click(By.css(`[data-sort="${key}"]`));
const count = async () => (await texts("[data-count]"))[0];

test("po generacích, všichni najednou a řazení záhlavím", async () => {
  await familyTree();
  await open();
  await el(By.css("[aria-modal] tr.group"));
  assert.equal((await texts("tr.group")).length, 2);
  await click(By.css('[data-view="all"]'));
  await waitNames("Jan Testovací", "Josef Testovací");
  assert.equal((await texts("tr.group")).length, 0);
  await sortBy("birth");
  await waitNames("Jan Testovací", "Josef Testovací");
  await sortBy("birth");
  await waitNames("Josef Testovací", "Jan Testovací");
  assert.equal(await (await inModal(By.xpath(".//th[button[@data-sort='birth']]"))).getAttribute("aria-sort"), "descending");
  await sortBy("birth_place");
  await waitNames("Josef Testovací", "Jan Testovací");
  await sortBy("name");
  await waitNames("Jan Testovací", "Josef Testovací");
});

test("tisk a Excel vezmou jen nalezené osoby a zobrazené sloupce", async () => {
  const box = await inModal(By.css('input[type="search"]'));
  await box.sendKeys("brno");
  await waitNames("Josef Testovací");
  assert.deepEqual(await texts("mark"), ["Brno"]);
  assert.match(await count(), /^1 z 2 osob · /);

  // sloupce pod jedním tlačítkem; Esc zavře jen nabídku
  await click(By.css("[data-columns]"));
  await click(By.xpath("//*[@aria-modal]//label[normalize-space(.)='Úmrtí']/input"));
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css(".popup"));
  assert.deepEqual((await texts("thead button")).map((s) => s.replace(/[▲▼]/, "")), ["Jméno", "Narození", "Místo narození", "Místo úmrtí"]);

  // tisk dostane jen to, co je v okně
  await driver.executeScript(
    "const real = window.fetch; window.__printed = null;" +
      "window.fetch = async (url, options) => {" +
      "  if (!String(url).endsWith('/calendar_print_pdf')) return real(url, options);" +
      "  window.fetch = real; window.__printed = JSON.parse(options.body).doc;" +
      "  return new Response('null', { status: 200, headers: { 'Content-Type': 'application/json', 'Tauri-Response': 'ok' } }); };",
  );
  await (await inModal(By.xpath(".//footer/button[contains(., 'Tisk')]"))).click();
  await driver.wait(() => driver.executeScript("return !!window.__printed"), 5000);
  const doc = await driver.executeScript("return window.__printed");
  const tables = doc.blocks.filter((b) => b.type === "table");
  assert.deepEqual(tables.flatMap((b) => b.rows), [["Josef Testovací", "1950", "Brno", ""]]);
  assert.deepEqual(tables[0].columns.map((c) => c.title), ["Jméno", "Narození", "Místo narození", "Místo úmrtí"]);
  assert.match(doc.subtitle, /brno/);

  await box.sendKeys("xyz");
  await waitNames();
  assert.equal(await (await inModal(By.xpath(".//footer/button[contains(., 'Tisk')]"))).isEnabled(), false);
});

test("volba hlavní osoby a návrat do seznamu po přechodu na osobu", async () => {
  const box = await inModal(By.css('input[type="search"]'));
  await box.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  await click(By.css('[data-view="generations"]'));
  await click(By.css("[data-root]"));
  await click(By.xpath("//*[@aria-modal]//div[contains(@class,'picker')]//button[contains(., 'Jan')]"));
  await gone(By.css(".popup"));
  await driver.wait(async () => /Jan/.test((await texts("[data-root]"))[0]), 5000);
  await waitNames("Josef Testovací", "Jan Testovací");
  await box.sendKeys("josef");
  await waitNames("Josef Testovací");
  await click(By.css("[aria-modal] button.person"));
  await gone(By.css("[aria-modal]"));
  await el(By.xpath("//h1[contains(., 'Josef')]"));
  await open();
  await waitNames("Josef Testovací");
  assert.equal(await (await inModal(By.css('input[type="search"]'))).getAttribute("value"), "josef");
});
