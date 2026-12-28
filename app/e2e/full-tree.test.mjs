// Strom na celé ploše okna: tlačítko v rohu plochy, návrat přes Esc a křížek. Syntetická data.
import { after, test } from "node:test";
import { assert, By, byText, click, driver, editLayout, el, gone, Key, settled, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

// zvolený druh stromu nesmí ovlivnit další soubory testů
after(async () => {
  await driver?.executeScript("localStorage.removeItem('treeLook')").catch(() => {});
});

useApp();

const OPEN = By.css("[data-full-tree='open']");
const CLOSE = By.css("[data-full-tree='close']");
const js = (code) => driver.executeScript(code);
const esc = () => driver.actions().sendKeys(Key.ESCAPE).perform();
const plane = () => js("const r = [...document.querySelectorAll('.right svg')].filter((s) => s.clientWidth > 300 || s.getBoundingClientRect().width > 300)[0].getBoundingClientRect(); return [r.left, r.top, innerWidth - r.right, innerHeight - r.bottom].map(Math.round)");
const fills = () => driver.wait(async () => (await plane()).every((v) => Math.abs(v) <= 1), 5000, "strom nevyplnil okno");
const isFull = async () => (await driver.findElements(CLOSE)).length === 1;
/** Střed prvku v okně (box má přes sebe text, klik na něj samotný by neprošel). */
const middle = (css) => js(`const r = document.querySelector("${css}").getBoundingClientRect(); return { x: Math.round(r.x + r.width / 2), y: Math.round(r.y + r.height / 2) }`);
/** Všechny boxy stromu jsou uvnitř plochy. */
const allInside = () =>
  js(
    "const c = document.querySelector('.canvas').getBoundingClientRect(); const n = [...document.querySelectorAll('.canvas svg g.node rect.box')]; return n.length > 1 && n.every((e) => { const r = e.getBoundingClientRect(); return r.left >= c.left && r.right <= c.right && r.top >= c.top && r.bottom <= c.bottom; })",
  );
/** Co je ve stromu uprostřed plochy (souřadnice stromu) a přiblížení. */
const centre = () =>
  js(
    "const s = document.querySelector('.canvas svg'), r = s.getBoundingClientRect(); const [x, y, k] = s.querySelector('g').getAttribute('transform').match(/-?[\\d.]+(?:e-?\\d+)?/g).map(Number); return [(r.width / 2 - x) / k, (r.height / 2 - y) / k, k]",
  );
const near = (a, b) => a.every((v, i) => Math.abs(v - b[i]) < 2);

test("strom vyplní okno a Esc nebo křížek ho vrátí", async () => {
  await familyTree();
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  // druh stromu mohl zůstat z předchozího souboru testů (třeba vějíř)
  await click(By.css("button[data-mode='relatives']"));
  await el(By.css(".canvas svg g.node"));
  await driver.wait(allInside, 5000, "po otevření není vidět celý strom");
  await driver.sleep(1600);

  await click(OPEN);
  await fills();
  assert.equal(await isFull(), true);
  await driver.wait(allInside, 5000, "na celé ploše není vidět celý strom");
  assert.equal(await (await driver.findElement(By.css(".app > header"))).isDisplayed(), false);
  await gone(OPEN);

  // Esc nejdřív zavře hledání, i když v něm už není kurzor, a teprve pak celou plochu
  await driver.actions().keyDown(Key.CONTROL).sendKeys("f").keyUp(Key.CONTROL).perform();
  await el(By.css("[data-tree-find]"));
  await js("document.activeElement.blur()");
  await esc();
  await gone(By.css("[data-tree-find]"));
  assert.equal(await isFull(), true);
  await esc();
  await gone(CLOSE);
  await el(By.css("ul.people"));
  await el(OPEN);
  await driver.wait(allInside, 5000, "po návratu není vidět celý strom");

  // přiblížený strom zůstane na svém místě, křížek ho vrátí stejně jako Esc
  for (let i = 0; i < 4; i++) await click(By.css(".zoom button[aria-label='Přiblížit'], .zoom button:nth-of-type(3)"));
  await js("document.querySelector('.canvas svg').dispatchEvent(new WheelEvent('wheel', { deltaX: 250, deltaY: 120, bubbles: true, cancelable: true }))");
  const before = await centre();
  await click(OPEN);
  await fills();
  await driver.wait(async () => near(await centre(), before), 3000, "střed plochy se posunul");
  await click(CLOSE);
  await gone(CLOSE);
  await driver.wait(async () => near(await centre(), before), 3000, "střed plochy se po návratu posunul");
});

test("dvojklik otevře kartu v běžném zobrazení, vějíř se roztáhne taky", async () => {
  await click(byText("Celý strom", "button"));
  await click(OPEN);
  await fills();
  await settled();
  await driver.actions().move(await middle(".canvas svg g.node.root rect.box")).click().pause(80).click().perform();
  await gone(CLOSE);
  await el(By.css(".detail"));
  await el(By.css("ul.people"));

  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  assert.equal(await isFull(), false);
  await click(By.css("button[data-mode='fan']"));
  await el(By.css(".fan svg .segment"));
  await click(OPEN);
  await fills();
  await esc();
  await gone(CLOSE);
  await click(By.css("button[data-mode='relatives']"));
});

test("v Moje stromy Esc nejdřív zruší výběr", async () => {
  await editLayout();
  await el(By.css(".views svg[data-ready]"));
  await driver.actions().move(await middle(".views svg g.node rect.box")).click().perform();
  await el(By.css(".float-bar"));
  await click(OPEN);
  await fills();
  await esc();
  await gone(By.css(".float-bar"));
  assert.equal(await isFull(), true);
  await esc();
  await gone(CLOSE);
  await el(By.css(".views .toolbar"));
});
