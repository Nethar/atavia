// Tabulátor ve formulářích událostí jde jen po políčkách a tlačítkách „+ …“; křížky a ikony
// u políček přeskočí a nahrazují je zkratky. Syntetická data.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, Key, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
const inEvent = (kind, root) => `${root}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='${kind}']]`;
const summary = (kind) => By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='${kind}']]`);
const box = "//*[@aria-modal]";

/** Kde je kurzor: datum, popisek údaje, nápověda v políčku, u tlačítka jeho text. */
const where = () =>
  driver.executeScript(`
    const a = document.activeElement;
    if (a.matches("input.date")) return "datum" + (a.getAttribute("aria-label") ? ":" + a.getAttribute("aria-label") : "");
    const label = a.closest("[data-detail], [data-description]")?.querySelector(".detail-label") ?? a.closest(".attr")?.querySelector(".label");
    if (a.matches("input") && label) return label.textContent.trim();
    if (a.matches("select")) return a.options[0].textContent.trim();
    return a.placeholder || a.textContent.trim().replace(/\\s+/g, " ") || a.title || a.tagName;`);
const press = (...keys) => driver.actions().sendKeys(...keys).perform();
async function walk(n, back = false) {
  const out = [];
  for (let i = 0; i < n; i++) {
    if (back) await driver.actions().keyDown(Key.SHIFT).sendKeys(Key.TAB).keyUp(Key.SHIFT).perform();
    else await press(Key.TAB);
    out.push(await where());
  }
  return out;
}
const chord = async (mods, key) => {
  let a = driver.actions();
  for (const m of mods) a = a.keyDown(m);
  a = a.sendKeys(key);
  for (const m of mods) a = a.keyUp(m);
  await a.perform();
};
const removeRow = () => chord([Key.CONTROL, Key.SHIFT], Key.BACK_SPACE);
const side = () => chord([Key.ALT], Key.ENTER);
const until = (text, message) => driver.wait(async () => (await where()) === text, 5000, message);

test("událost na kartě: z data na místo a odkazy, zpátky stejně", async () => {
  await newTreeWithPerson();
  // rozbalení z klávesnice postaví kurzor do data
  await driver.executeScript("arguments[0].focus()", await el(summary("Narození")));
  await press(Key.ENTER);
  await until("datum", "po rozbalení je kurzor v datu");
  await press("3.2.1890");
  assert.deepEqual(await walk(2), ["Místo", "+ porodní bába"]);
  await driver.actions().keyDown(Key.SHIFT).sendKeys(Key.TAB).keyUp(Key.SHIFT).perform();
  await press("Lhota");
  await el(By.xpath(`${inEvent("Narození", editor)}//button[contains(@class,'pin')]`));
  // připravený křest: dva kmotři, pak odkazy; šipka, křížky, kalendář, špendlík ani 🔗 nestojí v cestě
  const forward = ["+ porodní bába", "+ poznámka", "+ Pramen", "datum", "Místo", "kmotr", "kmotr", "+ kmotr", "+ křtil", "+ poznámka", "+ Pramen"];
  assert.deepEqual(await walk(forward.length), forward);
  assert.deepEqual(await walk(forward.length, true), ["Místo", ...forward.slice(0, -1)].reverse());
});

test("kalendář, propojení a křížky jdou z klávesnice zkratkou", async () => {
  await click(By.xpath(`${inEvent("Narození", editor)}//input[contains(@class,'date')]`));
  await side();
  await driver.wait(() => driver.executeScript("return document.activeElement.matches('.picker .day.selected')"), 5000, "kurzor je na vybraném dni");
  await press(Key.ESCAPE);
  await gone(By.css(".picker"));
  assert.equal(await where(), "datum");

  const godparents = () => driver.findElements(By.xpath(`${inEvent("Křest", editor)}//*[@data-detail]/input`));
  await (await godparents())[0].click();
  await side();
  await modal();
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
  assert.equal(await where(), "kmotr", "po zavření výběru je kurzor zpátky");
  // odebere jen kmotra, ne celý křest, a kurzor je v dalším políčku
  await removeRow();
  await until("kmotr");
  assert.equal((await godparents()).length, 1);

  await click(By.xpath(`${inEvent("Narození", editor)}//input[contains(@class,'date')]`));
  await chord([Key.ALT], Key.ARROW_UP);
  await el(summary("Narození"));
  assert.match(await where(), /^Narození/);
});

test("bydliště: políčka, sponka a mezi tlačítky řádku šipkami", async () => {
  const section = await el(By.css('.card-editor .periods[data-kind="residence"]'));
  await (await section.findElement(byText("+ Přidat", "button"))).click();
  await until("Místo");
  await press("Praha");
  const order = await walk(3);
  assert.equal(order[0], "datum:Datum");
  assert.equal(order[2], "📎");
  await press(Key.ARROW_RIGHT);
  assert.equal(await where(), "✕", "vypnuté šipky pořadí se přeskočí");
  await press(Key.ARROW_LEFT, Key.ARROW_LEFT);
  assert.equal(await where(), "od–do");
});

test("okno Svazek: z data na místo a svědky, křížek události až zkratkou", async () => {
  await click(By.xpath("//button[normalize-space(.)='+ Přidat partnera']"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Eva");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await click(byText("upravit", "button"));
  await modal();
  await (await inModal(By.css("input.date"))).click();
  await press("20.11.1827");
  const forward = ["Místo", "svědek", "svědek", "+ oddávající", "+ svědek", "+ poznámka", "+ Pramen", "+ Přidat událost…", "Zavřít"];
  assert.deepEqual(await walk(forward.length), forward);
  await (await inModal(By.css('input[placeholder="Místo"]'))).click();
  await removeRow();
  await gone(By.xpath(inEvent("Sňatek", box)));
  assert.equal(await where(), "+ Přidat událost…");
});
