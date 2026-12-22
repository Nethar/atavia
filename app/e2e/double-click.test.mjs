// Dvojklik na osobu tam, kde se po prvním kliku obsah překreslí (strom, vějíř, mini strom na kartě):
// druhý klik patří osobě z prvního kliku, ať je pod myší mezitím kdokoli.
import { after, test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, settled, useApp } from "./helpers.mjs";

// zvolený druh stromu nesmí ovlivnit další soubory testů
after(async () => {
  await driver?.executeScript("localStorage.removeItem('treeLook')").catch(() => {});
});

useApp();

async function addRelative(button, given) {
  await click(byText(button, "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

/** Střed prvku v okně. */
async function center(locator) {
  const e = await el(locator);
  return driver.executeScript(
    "const r = arguments[0].getBoundingClientRect(); return [Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2)]",
    e,
  );
}

/** Dva kliky myší na stejné místo s danou prodlevou. */
async function clickTwice([x, y], pause) {
  await driver.actions().move({ x, y }).click().pause(pause).click().perform();
}

async function clickAt([x, y]) {
  await driver.actions().move({ x, y }).click().perform();
}

const box = (given) => By.xpath(`//*[local-name()='g' and contains(@class,'node')][contains(., '${given}')]/*[local-name()='g' or local-name()='rect'][1]`);
const rootBox = (given) => By.xpath(`//*[local-name()='g' and contains(@class,'node') and contains(@class,'root')][contains(., '${given}')]`);
const heading = async () => (await el(By.css("h1"))).getText();

/** Poloha a zvětšení plochy stromu nebo vějíře. */
const place = () => driver.executeScript("return document.querySelector('.canvas > svg > g').getAttribute('transform')");
const openTree = () => click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));

test("dvojklik ve stromu otevře kartu a strom se nezmění", async () => {
  await newTreeWithPerson();
  await addRelative("+ Přidat otce", "Josef");
  await addRelative("+ Přidat matku", "Marie");
  await addRelative("+ Přidat dítě", "Karel");
  await openTree();
  await click(byText("Příbuzenstvo", "button"));
  await el(rootBox("Jan"));
  await settled();
  const before = await place();
  // zapíše každou změnu hlavní osoby: při dvojkliku se strom nesmí překreslit ani na chvíli
  await driver.executeScript(`
    window.__roots = [];
    new MutationObserver(() => {
      const r = document.querySelector('svg g.node.root');
      if (r && !r.textContent.includes('Jan')) window.__roots.push(r.textContent);
    }).observe(document.querySelector('.canvas > svg'), { subtree: true, childList: true, attributes: true });
  `);
  await clickTwice(await center(box("Josef")), 80);
  await el(containing("Josef Testovací", "h1"));
  await settled();
  assert.match(await heading(), /^Josef/);
  await openTree();
  await el(rootBox("Jan"));
  assert.equal(await place(), before);
  assert.deepEqual(await driver.executeScript("return window.__roots"), []);
});

test("pomalejší dvojklik otevře správnou kartu a strom se vrátí", async () => {
  // druhý klik přijde, až když se strom přenesl na Josefa a pod myší je někdo jiný
  await clickTwice(await center(box("Josef")), 380);
  await el(containing("Josef Testovací", "h1"));
  await settled();
  assert.match(await heading(), /^Josef/);
  await openTree();
  await el(rootBox("Jan"));
});

test("jeden klik osobu hned označí a strom se na ni přenese", async () => {
  await settled();
  await clickAt(await center(box("Josef")));
  // Josefova karta už byla otevřená, strom se na něj přesto přenese
  await el(rootBox("Josef"));
  await driver.sleep(700);
  await settled();
  await clickAt(await center(box("Jan")));
  await el(rootBox("Jan"));
  await driver.sleep(700);
  await settled();
  // označení je vidět dřív, než se strom přenese
  const marked = await driver.executeScript(`
    const b = [...document.querySelectorAll('svg g.node')].find((g) => g.textContent.includes('Karel'));
    const o = { bubbles: true, detail: 1, clientX: 5, clientY: 5 };
    b.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, pointerType: 'mouse' }));
    b.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, pointerType: 'mouse' }));
    b.dispatchEvent(new MouseEvent('click', o));
    return new Promise((r) => setTimeout(() => r([b.classList.contains('selected'), b.classList.contains('root')]), 60));
  `);
  assert.deepEqual(marked, [true, false]);
  await el(rootBox("Karel"));
});

test("dvojklik ve vějíři otevře kartu a vějíř se nezmění", async () => {
  await click(byText("Vějíř", "button"));
  await el(By.css('svg g.segment[data-number="4"]'));
  await settled();
  const before = await place();
  await clickTwice(await center(By.css('svg g.segment[data-number="4"] text')), 80);
  await el(containing("Josef Testovací", "h1"));
  await openTree();
  assert.match(await (await el(By.css('svg g.segment[data-number="1"]'))).getText(), /Karel/);
  assert.equal(await place(), before);
  await click(byText("Karta osoby", "button"));
});

test("dvojklik v mini stromu na kartě neotevře dalšího příbuzného", async () => {
  await click(By.xpath("//*[@data-mini='child'][contains(., 'Jan')]"));
  await el(containing("Jan Testovací", "h1"));
  await click(By.xpath("//*[@data-mini='child'][contains(., 'Karel')]"));
  await el(containing("Karel", "h1"));
  await settled();
  // na kartě Jana jsou v témže řádku jeho rodiče: vlevo od středu je otec Josef
  const [x, y] = await center(By.xpath("//*[@data-mini='parent'][contains(., 'Jan')]"));
  await clickTwice([x - 25, y], 300);
  await el(containing("Jan Testovací", "h1"));
  await settled();
  assert.match(await heading(), /^Jan/);
});
