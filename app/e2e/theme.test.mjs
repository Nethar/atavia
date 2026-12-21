// Motivy vzhledu v Nastavení: projeví se hned, uloží se zavřením okna (i Esc) a v žádném
// motivu nic nepřetéká (lišta, karta osoby, strom), i s větším písmem motivu Čitelný.
import { after, test } from "node:test";
import { assert, byText, click, driver, el, gone, inModal, newTreeWithPerson, By, Key, useApp } from "./helpers.mjs";

// motiv zůstává v úložišti programu, nesmí ovlivnit další soubory testů
after(async () => {
  await driver?.executeScript("localStorage.removeItem('atavia.theme')").catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
});

useApp();

const current = () => driver.executeScript("return document.documentElement.dataset.theme ?? 'default'");

async function openSettings() {
  await click(By.css("header button[title='Nastavení']"));
  await el(By.css("[aria-modal]"));
}

async function pick(theme) {
  const b = await inModal(By.css(`[data-theme-option='${theme}']`));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", b);
  await b.click();
}

async function noOverflow(where) {
  const [hs, hc, ds, w] = await driver.executeScript(
    "const h = document.querySelector('header'); return [h.scrollWidth, h.clientWidth, document.documentElement.scrollWidth, innerWidth]",
  );
  assert.ok(hs <= hc && ds <= w, `${where}: okno přetéká (${hs}/${hc}, ${ds}/${w})`);
}

test("motiv se vybírá v Nastavení a zavřením okna se zapamatuje", async () => {
  // výchozí stav i po předchozím běhu
  await driver.executeScript("localStorage.removeItem('atavia.theme'); delete document.documentElement.dataset.theme");
  await newTreeWithPerson();
  assert.equal(await current(), "default");

  // motiv se projeví hned a zavření okna klávesou Esc ho uloží
  await openSettings();
  await pick("kronika");
  assert.equal(await current(), "kronika");
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
  assert.equal(await current(), "kronika");
  assert.equal(await driver.executeScript("return localStorage.getItem('atavia.theme')"), "kronika");

  // každý motiv uložený: platí v okně i po obnovení stránky a nic nepřetéká
  for (const theme of ["kronika", "citelny", "default"]) {
    await openSettings();
    await pick(theme);
    await (await inModal(byText("Zavřít", "button"))).click();
    await gone(By.css("[aria-modal]"));
    assert.equal(await current(), theme);
    await noOverflow(`${theme}, karta osoby`);
    await click(byText("Strom", "button"));
    // vlastní druh stromu (ne vějíř, který boxy nemá), nezávisle na předchozích testech
    await click(By.css('button[data-mode="relatives"]'));
    await el(By.css("svg g.node"));
    await noOverflow(`${theme}, strom`);
    await click(byText("Karta osoby", "button"));
  }
  // nový rodokmen je v naposledy otevřených; bez nich začne okno úvodní obrazovkou
  await driver.executeScript("localStorage.removeItem('recentFiles')");
  await driver.navigate().refresh();
  await el(byText("Nový rodokmen", "button"));
  assert.equal(await current(), "default");
});

test("náhledy motivů v Nastavení vypadají stejně, ať je zvolený kterýkoli motiv", async () => {
  const looks = () =>
    driver.executeScript(`return [...document.querySelectorAll('[data-theme-option]')].map((b) => {
      const s = getComputedStyle(b), n = getComputedStyle(b.querySelector('.name'));
      return [s.backgroundColor, s.fontSize, n.fontFamily, getComputedStyle(b.querySelector('.box')).borderLeftColor].join('|');
    }).join(' / ')`);
  await openSettings();
  let first;
  for (const theme of ["default", "kronika", "citelny"]) {
    await pick(theme);
    assert.equal(await current(), theme);
    const now = await looks();
    if (first === undefined) first = now;
    else assert.equal(now, first, `náhledy se změnily po výběru motivu ${theme}`);
  }
  await pick("default");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
