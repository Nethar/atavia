// Přesouvání oddílů karty osoby tažením za nadpis: do jiného sloupce, v rámci sloupce, zvlášť pro
// každý počet sloupců, zrušení klávesou Esc a návrat k výchozímu pořadí. Syntetická data.
import { test } from "node:test";
import { assert, By, click, driver, el, gone, Key, settled, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const js = (code, ...args) => driver.executeScript(code, ...args);
const setLayout = async (value, count) => {
  await js("localStorage.setItem('cardLayout', arguments[0]); window.dispatchEvent(new StorageEvent('storage', { key: 'cardLayout' }));", value);
  await el(By.css(`.card-host > .card.cols-${count}`));
};
/** Oddíly po sloupcích, jak jsou na stránce (bez řádku s číslem osoby). */
const layout = () =>
  js(
    "return [...document.querySelectorAll('.card-host > .card > .col')].filter((c) => getComputedStyle(c).display !== 'none' || c.matches('.top'))" +
      ".map((c) => [...c.children].map((s) => s.dataset.section).filter((s) => s !== 'info'));",
  );
const HEAD = (id) => By.css(`[data-section="${id}"] > h2, [data-section="${id}"] > section > h2, [data-section="${id}"] > section > .head h2`);
/** Přetáhne oddíl `id` na horní (nebo dolní) okraj oddílu `to`. */
async function drag(id, to, { bottom = false, drop = true } = {}) {
  await js("document.querySelector('.detail').scrollTo(0, 0)");
  await settled();
  const from = await el(HEAD(id));
  const r = await js("const r = document.querySelector(`[data-section=\"${arguments[0]}\"]`).getBoundingClientRect(); return { x: r.left + 40, top: r.top, bottom: r.bottom };", to);
  const y = Math.round(bottom ? r.bottom - 3 : r.top + 3);
  await driver.actions().move({ origin: from }).press().move({ origin: "pointer", x: 10, y: 10 }).move({ x: Math.round(r.x), y }).perform();
  await el(By.css("[data-section-line]"));
  if (!drop) return;
  await driver.actions().release().perform();
  assert.equal((await driver.findElements(By.css("[data-section-line]"))).length, 0);
}

test("oddíl karty jde přetáhnout za nadpis a rozložení se pamatuje pro každý počet sloupců", async () => {
  await familyTree();
  // úpravy přímo na kartě (výchozí v programu; familyTree zakládá osoby v okně)
  await js("localStorage.setItem('cardEditInline', '1'); window.dispatchEvent(new StorageEvent('storage', { key: 'cardEditInline' }));");
  await el(HEAD("person"));
  // menší písmo: celá karta i se sloupci se vejde na malou obrazovku
  await js("document.documentElement.style.fontSize = '7px'");
  await setLayout("two", 2);
  // [nad záhlavím, levý, pravý]
  assert.deepEqual(await layout(), [[], ["person", "events", "periods", "details", "notes"], ["parents", "unions", "media"]]);

  // rozepsaný a ještě neuložený údaj přesun přežije a uloží se
  const note = await el(By.css('[data-section="notes"] textarea'));
  await note.sendKeys("Přesunutá poznámka");
  await drag("notes", "parents");
  assert.deepEqual(await layout(), [[], ["person", "events", "periods", "details"], ["notes", "parents", "unions", "media"]]);
  assert.equal(await js("return document.querySelector('[data-section=\"notes\"] textarea').value"), "Přesunutá poznámka");
  await el(By.xpath("//div[contains(@class,'status')][contains(., 'Uloženo')]"));

  // z rodiny mezi údaje, na konec sloupce a v rámci sloupce
  await drag("media", "details", { bottom: true });
  await drag("events", "person");
  const two = [[], ["events", "person", "periods", "details", "media"], ["notes", "parents", "unions"]];
  assert.deepEqual(await layout(), two);

  // Esc tažení zruší
  await drag("unions", "events", { drop: false });
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await driver.actions().release().perform();
  assert.deepEqual(await layout(), two);

  // tři sloupce mají vlastní (výchozí) rozložení
  await setLayout("three", 3);
  assert.deepEqual(await layout(), [[], ["person", "details", "notes"], ["events", "periods"], ["parents", "unions", "media"]]);
  await drag("media", "periods", { bottom: true });
  assert.deepEqual((await layout())[2], ["events", "periods", "media"]);

  // v jednom sloupci jsou rodiče nad záhlavím a jdou dát i pod něj a zpět
  await setLayout("one", 1);
  assert.deepEqual((await layout())[0], ["parents"]);
  await drag("parents", "events");
  let one = await layout();
  assert.deepEqual([one[0], one[1].slice(0, 3)], [[], ["person", "parents", "events"]]);
  const head = await js("const r = document.querySelector('.card > .person').getBoundingClientRect(); return [r.left + 30, r.top + 5].map(Math.round);");
  await driver.actions().move({ origin: await el(HEAD("parents")) }).press().move({ origin: "pointer", x: 10, y: 10 }).move({ x: head[0], y: head[1] }).release().perform();
  one = await layout();
  assert.deepEqual([one[0], one[1].slice(0, 2)], [["parents"], ["person", "events"]]);

  // návrat ke dvěma: rozložení se pamatuje i pro jinou osobu
  await setLayout("two", 2);
  assert.deepEqual(await layout(), two);
  await click(By.css("ul.people li:not(.group) button:not(.active)"));
  await driver.sleep(300);
  assert.deepEqual((await layout())[1].slice(0, 2), ["events", "person"]);
  assert.equal(await js("return document.querySelectorAll('[data-section=\"person\"]').length"), 1, "oddíly předchozí osoby zmizely");

  // výchozí pořadí
  await settled();
  await click(By.css("[data-reset-sections]"));
  await gone(By.css("[data-reset-sections]"));
  assert.deepEqual((await layout())[1].slice(0, 2), ["person", "events"]);
  assert.equal(await js("return localStorage.getItem('cardSections2')"), null);
});

test("kliknutí na nadpis ani tažení za tlačítko v nadpisu oddíl nepřesune", async () => {
  const before = await layout();
  await click(HEAD("events"));
  const button = await el(By.css('[data-section="media"] .head button'));
  await driver.actions().move({ origin: button }).press().move({ origin: "pointer", x: -60, y: -40 }).release().perform();
  assert.deepEqual(await layout(), before);
});

test("změna počtu sloupců během tažení ho zruší a oddíly zůstanou celé", async () => {
  await js("window.__errors = []; window.addEventListener('error', (e) => window.__errors.push(e.message));");
  await setLayout("three", 3);
  const three = await layout();
  // cíl ve třetím sloupci, který po přepnutí na dva sloupce neexistuje
  await drag("events", "unions", { drop: false });
  await setLayout("two", 2);
  const two = await layout();
  assert.equal((await driver.findElements(By.css("[data-section-line]"))).length, 0, "tažení skončilo");
  await driver.actions().release().perform();
  assert.deepEqual(await layout(), two);
  await setLayout("three", 3);
  assert.deepEqual(await layout(), three);
  assert.deepEqual(await js("return window.__errors"), []);
});
