// Levý pruh: Karta / Strom, tenká podoba a vlastní tlačítka. Syntetická data.
import { test } from "node:test";
import { assert, By, click, driver, el, gone, inModal, Key, modal, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

const BAR = By.css("[data-side-bar]");
const PICKER = By.css("[data-action-picker]");
const own = async () => driver.executeScript("return [...document.querySelectorAll('[data-side-bar] [data-action]')].map((b) => b.dataset.action)");
const saved = async () => JSON.parse(await driver.executeScript("return localStorage.getItem('sideBar')"));
const pick = (id) => click(By.css(`[data-pick=${id}]`));
const width = async () => (await (await el(BAR)).getRect()).width;
const closePicker = async () => {
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(PICKER);
};

test("pruh přepíná kartu a strom a jde zúžit na ikony", async () => {
  await driver.manage().window().setRect({ width: 1280, height: 800 });
  await familyTree();
  await click(By.css("[data-view=tree]"));
  await el(By.css("[data-view=tree].on"));
  await el(By.css("[data-tree-settings]"));
  await click(By.css("[data-view=card]"));
  await el(By.css("[data-view=card].on"));

  const wide = await width();
  await click(By.css("[data-bar-width]"));
  await driver.wait(async () => (await width()) < wide, 3000);
  assert.equal(Math.round(await width()), 40);
  // bez názvů, ale tlačítka zůstala a název mají v bublině
  assert.equal(await driver.executeScript("return document.querySelector('[data-view=tree] span').offsetWidth"), 0);
  assert.equal(await (await el(By.css("[data-view=tree]"))).getAttribute("title"), "Strom");
  assert.equal((await saved()).thin, true);
  await click(By.css("[data-bar-width]"));
  await driver.wait(async () => (await width()) === wide, 3000);
});

// Před prvním kliknutím pravým tlačítkem: ovladač WebKitu ho pak pořád „drží“ a tažení nejde.
test("pořadí tlačítek: přetažením, tlačítko se přitom nespustí", async () => {
  const button = (id) => el(By.css(`[data-action=${id}]`));
  // tažení po krocích, puštění v horní nebo dolní polovině cíle
  const dragTo = async (from, target, half, end = (a) => a.release()) => {
    const r = await (await button(target)).getRect();
    const y = Math.round(r.y + r.height / 2 + half * (r.height / 4));
    const x = Math.round(r.x + r.width / 2);
    await driver.actions({ async: true }).move({ origin: await button(from) }).press().move({ x, y: y - 3, duration: 100 }).move({ x, y, duration: 100 }).perform();
    await el(By.css("[data-action-line]"));
    await end(driver.actions({ async: true })).perform();
    await gone(By.css("[data-action-line]"));
  };
  await click(By.css("[data-pick-actions]"));
  for (const id of ["stats", "merge", "fan"]) await pick(id);
  await closePicker();
  await dragTo("fan", "stats", -1);
  assert.deepEqual(await own(), ["fan", "stats", "merge"]);
  assert.deepEqual((await saved()).actions, ["fan", "stats", "merge"]);
  await dragTo("fan", "merge", 1);
  assert.deepEqual(await own(), ["stats", "merge", "fan"]);
  // řadit jde i při otevřeném výběru, ten zůstane otevřený
  await click(By.css("[data-pick-actions]"));
  await el(PICKER);
  await dragTo("fan", "merge", -1);
  assert.deepEqual(await own(), ["stats", "fan", "merge"]);
  await dragTo("fan", "merge", 1);
  await el(PICKER);
  // kliknutí do prázdného místa v pruhu i na jeho ostatní tlačítka výběr zavře
  await driver.actions().move({ origin: await el(By.css("[data-side-bar] .space")) }).press().release().perform();
  await gone(PICKER);
  await click(By.css("[data-pick-actions]"));
  await el(PICKER);
  await click(By.css("[data-view=card]"));
  await gone(PICKER);
  // puštění na sobě ani Esc nic nezmění a akce se nespustí
  await dragTo("stats", "stats", 1);
  await dragTo("fan", "stats", -1, (a) => a.sendKeys(Key.ESCAPE).release());
  assert.deepEqual(await own(), ["stats", "merge", "fan"]);
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0);
  // po tažení jde tlačítko dál normálně spustit
  await click(By.css("[data-action=stats]"));
  await modal();
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
  // zpátky do prázdného pruhu
  await click(By.css("[data-pick-actions]"));
  for (const id of ["stats", "merge", "fan"]) await pick(id);
  await closePicker();
});

const TEN = ["stats", "merge", "fan", "web", "gaps", "map", "media", "print", "video", "audit"];
const seen = async () => driver.executeScript("return [...document.querySelectorAll('[data-side-bar] [data-action]')].filter((b) => b.offsetHeight).map((b) => b.dataset.action)");
const fits = () => driver.executeScript("const b = document.querySelector('[data-side-bar]'); return b.scrollHeight <= b.clientHeight");
const setBar = async (value) => {
  await driver.executeScript("localStorage.setItem('sideBar', JSON.stringify(arguments[0]))", value);
  await driver.navigate().refresh();
  await el(BAR);
  await el(By.css("[data-view=card]"));
};
/** Změní výšku okna a počká, až je v pruhu tolik tlačítek, kolik má být. */
const resize = async (height, right, what) => {
  await driver.manage().window().setRect({ width: 1280, height });
  await driver.wait(async () => right(await seen()) && (await fits()), 5000, what);
  return seen();
};

test("co se nevejde, je pod Další; ve větším okně se to vrátí", async () => {
  await setBar({ thin: false, actions: TEN });
  const some = await resize(800, (s) => s.length >= 5 && s.length < 10, "v okně 800 má být vidět jen část tlačítek");
  assert.deepEqual(some, TEN.slice(0, some.length), "schovaná jsou ta spodní");
  assert.deepEqual(await own(), TEN);
  const list = async () => {
    await click(By.css("[data-more-actions]"));
    await el(By.css("[data-more-list]"));
    return driver.executeScript("return [...document.querySelectorAll('[data-more-action]')].map((b) => b.dataset.moreAction)");
  };
  assert.deepEqual(await list(), TEN.slice(some.length));
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[data-more-list]"));

  // z nabídky Další do pruhu a z pruhu na Další
  const drag = async (from, to, dy) => {
    const r = await (await el(to)).getRect();
    const [x, y] = [Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2 + dy)];
    await driver.actions({ async: true }).move({ origin: await el(from) }).press().move({ x, y: y - 3, duration: 100 }).move({ x, y, duration: 100 }).perform();
    await el(By.css("[data-action-line]"));
    await driver.actions({ async: true }).release().perform();
    await gone(By.css("[data-more-list]"));
  };
  await list();
  await drag(By.css("[data-more-action=audit]"), By.css("[data-action=stats]"), -12);
  assert.deepEqual(await own(), ["audit", ...TEN.slice(0, 9)]);
  assert.equal((await seen())[0], "audit");
  await drag(By.css("[data-action=audit]"), By.css("[data-more-actions]"), 10);
  const order = await own();
  assert.equal(order.indexOf("audit"), some.length);
  assert.ok(!(await seen()).includes("audit"));
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0, "tažení nic nespustí");

  // spuštění z nabídky
  await list();
  await click(By.css("[data-more-action=audit]"));
  await el(By.css("[aria-modal], [data-panel]"));
  await setBar({ thin: false, actions: TEN });

  // v nízkém okně jen ikony, v tenkém pruhu se jich vejde víc, ve vysokém okně všechny a Další zmizí
  await resize(600, (s) => s.length > 0 && s.length < 10, "nízké okno");
  await driver.executeScript("document.querySelector('[data-bar-width]').click()");
  await driver.wait(fits, 3000);
  await driver.executeScript("document.querySelector('[data-bar-width]').click()");
  await resize(1000, (s) => s.length === 10, "do vysokého okna se vejdou všechna");
  assert.equal(await driver.executeScript("return document.querySelector('[data-more-actions]').offsetHeight"), 0);
  await driver.manage().window().setRect({ width: 1280, height: 800 });
  await setBar({ thin: false, actions: [] });
});

test("vlastní tlačítka: výběr, nejvýš deset, spuštění a odebrání", async () => {
  assert.deepEqual(await own(), []);
  await click(By.css("[data-pick-actions]"));
  await el(PICKER);
  assert.equal((await driver.findElements(By.css("[data-pick]"))).length, 18);
  for (const id of ["stats", "merge", "fan", "web", "gaps"]) await pick(id);
  assert.deepEqual(await own(), ["stats", "merge", "fan", "web", "gaps"]);
  const rest = ["map", "media", "print", "video", "audit"];
  for (const id of rest) await pick(id);
  assert.equal(await (await el(By.css("[data-pick=book]"))).isEnabled(), false);
  await pick("web");
  assert.equal(await (await el(By.css("[data-pick=book]"))).isEnabled(), true);
  for (const id of rest) await pick(id);
  await closePicker();
  assert.deepEqual((await saved()).actions, ["stats", "merge", "fan", "gaps"]);

  await click(By.css("[data-action=fan]"));
  await el(By.css(".fan [data-tree-settings]"));
  await el(By.css("[data-view=tree].on"));
  await click(By.css("[data-action=stats]"));
  await modal();
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));

  // pravé tlačítko myši: odebrat a znovu otevřít výběr
  const menuItem = async (text) => {
    await driver.actions().contextClick(await el(By.css("[data-action=gaps]"))).perform();
    await click(By.xpath(`//button[normalize-space(.)='${text}']`));
  };
  await menuItem("Změnit tlačítka…");
  await el(PICKER);
  await closePicker();
  await menuItem("Odebrat z pruhu");
  await gone(By.css("[data-action=gaps]"));
  assert.deepEqual((await saved()).actions, ["stats", "merge", "fan"]);
});

test("pořadí tlačítek z nabídky", async () => {
  const button = (id) => el(By.css(`[data-action=${id}]`));
  const menuItem = async (id, text) => {
    await driver.actions().contextClick(await button(id)).perform();
    await click(By.xpath(`//button[normalize-space(.)='${text}']`));
  };
  await menuItem("fan", "Posunout výš");
  assert.deepEqual(await own(), ["stats", "fan", "merge"]);
  await menuItem("stats", "Posunout níž");
  assert.deepEqual(await own(), ["fan", "stats", "merge"]);
});

test("každá akce výběru něco spouští", async () => {
  const { actions: before } = await saved();
  // po pěti, tolik se jich do okna vejde
  for (const id of before) await driver.executeScript("document.querySelector('[data-pick-actions]').click()").then(() => pick(id)).then(closePicker);
  const all = ["evidence", "gaps", "audit", "sources", "media", "fan", "map", "stats", "anniversaries", "print", "web", "video", "book", "merge", "import", "export", "backupFolder", "backup"];
  for (let i = 0; i < all.length; i += 5) {
    const five = all.slice(i, i + 5);
    await click(By.css("[data-pick-actions]"));
    for (const id of five) await pick(id);
    assert.deepEqual(await own(), five);
    const off = await driver.executeScript("return [...document.querySelectorAll('[data-side-bar] [data-action]:disabled')].map((b) => b.dataset.action)");
    assert.deepEqual(off, []);
    for (const id of five) await pick(id);
    await closePicker();
  }
});

test("záloha: jedno tlačítko otevře okno, druhé zálohuje znovu", async () => {
  await click(By.css("[data-pick-actions]"));
  for (const id of ["backupFolder", "backup"]) await pick(id);
  await closePicker();
  // rodokmen zatím žádnou složku nemá: okno otevřou obě
  for (const id of ["backupFolder", "backup"]) {
    await click(By.css(`[data-action=${id}]`));
    await inModal(By.css("[data-testid='folder-export-dir']"));
    await driver.actions().sendKeys(Key.ESCAPE).perform();
    await gone(By.css("[aria-modal]"));
  }
  await click(By.css("[data-pick-actions]"));
  for (const id of ["backupFolder", "backup"]) await pick(id);
  await closePicker();
});

test("v nízkém okně se všechno vejde a v pruhu není posuvník", async () => {
  await click(By.css("[data-pick-actions]"));
  for (const id of ["stats", "merge", "fan", "web", "gaps"]) await pick(id);
  await closePicker();
  await driver.manage().window().setRect({ width: 1024, height: 600 });
  await driver.wait(
    () => driver.executeScript("const b = document.querySelector('[data-side-bar]'); return innerHeight <= 640 && b.scrollHeight <= b.clientHeight"),
    5000,
    "tlačítka se do nízkého okna nevejdou",
  );
  // Nastavení je dole v pruhu
  await click(By.css("[data-side-bar] [data-settings]"));
  await inModal(By.css("[data-density-option='compact']"));
});
