// Časová osa: úsečky životů, historické události v pozadí, vlastní událost, přechod na osobu.
// Data jsou syntetická.
import { test } from "node:test";
import { assert, By, byText, containing, driver, el, gone, inModal, Key, modal, useApp } from "./helpers.mjs";
import { closeModal, familyTree, openTool } from "./search-data.mjs";

useApp();

const svgText = () => driver.executeScript("return document.querySelector('.scroll svg')?.textContent ?? ''");

test("rodokmen se dvěma osobami", async () => {
  await driver.executeScript("localStorage.removeItem('timelineEvents'); localStorage.removeItem('timeline')");
  await familyTree();
});

test("časová osa s historickými událostmi", async () => {
  await openTool("Časová osa…");
  await el(By.css(".scroll svg"));
  assert.equal((await driver.findElements(By.css(".scroll svg g.person"))).length, 2);
  await driver.wait(async () => (await svgText()).includes("1. světová válka"), 5000);

  // vypnutí historických událostí
  const history = await inModal(By.xpath(".//label[contains(., 'historické události')]/input"));
  await history.click();
  await driver.wait(async () => !(await svgText()).includes("1. světová válka"), 5000);
  await history.click();
  await driver.wait(async () => (await svgText()).includes("1. světová válka"), 5000);

  // vlastní událost
  await (await inModal(byText("Události…", "button"))).click();
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 2, 5000);
  const top = async (by) => {
    const dialogs = await driver.findElements(By.css("[aria-modal]"));
    return dialogs[dialogs.length - 1].findElement(by);
  };
  await (await top(byText("+ Přidat událost", "button"))).click();
  await (await top(By.css('input[aria-label="Název"]'))).sendKeys("Stavba nádraží");
  const from = await top(By.css('input[aria-label="Od"]'));
  await from.sendKeys("1925");
  await (await top(By.css('input[aria-label="Do"]'))).click();
  await (await top(byText("Hotovo", "button"))).click();
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 1, 5000);
  await driver.wait(async () => (await svgText()).includes("Stavba nádraží"), 5000);

  // klik na řádek osoby přejde na ni
  await driver.executeScript(
    "[...document.querySelectorAll('.scroll g.person')].find((g) => g.textContent.includes('Josef'))" +
      ".dispatchEvent(new MouseEvent('click', { bubbles: true }))",
  );
  await gone(By.css("[aria-modal]"));
  await el(containing("Josef Testovací", "h1"));
});

test("okno si pamatuje vlastní události", async () => {
  await openTool("Časová osa…");
  await driver.wait(async () => (await svgText()).includes("Stavba nádraží"), 5000);
  await modal();
  await closeModal();
});

test("záhlaví s roky a sloupec jmen zůstávají při posouvání na místě", async () => {
  await openTool("Časová osa…");
  await el(By.css(".pinned.side g.person"));
  // přiblížení, aby šla osa posouvat do strany
  for (let i = 0; i < 4; i++) await (await inModal(By.css('button[aria-label="Roztáhnout osu"]'))).click();
  const state = () =>
    driver.executeScript(
      "const s = document.querySelector('.scroll'), h = document.querySelector('.pinned.head'), d = document.querySelector('.pinned.side');" +
        "return { scroll: s.scrollWidth > s.clientWidth, headTop: h.getBoundingClientRect().top - s.getBoundingClientRect().top," +
        " sideLeft: d.getBoundingClientRect().left - s.getBoundingClientRect().left, years: h.textContent," +
        " names: d.textContent, shift: h.firstElementChild.style.transform };",
    );
  const before = await state();
  assert.ok(before.scroll, "osa je širší než okno");
  assert.match(before.years, /19\d0/);
  assert.match(before.names, /Josef/);
  await driver.executeScript("const s = document.querySelector('.scroll'); s.scrollLeft = 300; s.dispatchEvent(new Event('scroll'))");
  await driver.wait(async () => (await state()).shift === "translateX(-300px)", 5000, "záhlaví se neposunulo s osou");
  const after = await state();
  assert.equal(after.headTop, before.headTop);
  assert.equal(after.sideLeft, before.sideLeft);
  assert.match(after.names, /Josef/);
  // klik na jméno v ukotveném sloupci přejde na osobu
  await driver.executeScript(
    "[...document.querySelectorAll('.pinned.side g.person')].find((g) => g.textContent.includes('Josef'))" +
      ".dispatchEvent(new MouseEvent('click', { bubbles: true }))",
  );
  await gone(By.css("[aria-modal]"));
  await el(containing("Josef Testovací", "h1"));
});

test("volba ID u jmen a sloupec jmen podle nejdelšího jména", async () => {
  await openTool("Časová osa…");
  await el(By.css(".pinned.side g.person"));
  const names = () => driver.executeScript("return document.querySelector('.pinned.side').textContent");
  // celé jméno s příjmením se vejde, nic se nezkracuje
  assert.ok(!(await names()).includes("…"), "jméno je zkrácené");
  assert.match(await names(), /Josef Testovací/);
  const idBox = await inModal(By.xpath(".//label[contains(., 'ID u jmen')]/input"));
  await idBox.click();
  await driver.wait(async () => (await driver.findElements(By.css(".pinned.side tspan"))).length === 2, 5000);
  await idBox.click();
  await driver.wait(async () => (await driver.findElements(By.css(".pinned.side tspan"))).length === 0, 5000);
  await closeModal();
});

test("tisk a export s náhledem", async () => {
  await driver.executeScript("localStorage.removeItem('print')");
  await openTool("Časová osa…");
  await (await inModal(byText("Tisk a export…", "button"))).click();
  await el(By.xpath("//h2[normalize-space(.)='Tisk a export časové osy']"));
  await el(By.css("[data-print-preview='ready']"));
  const size = async () => (await el(By.css("[data-print-size]"))).getText();
  assert.match(await size(), /^A4 na (výšku|šířku)\..*Písmo údajů na papíru: asi/s);
  // obrázek vyplní papír beze zbytku: okno počítá se stejným rozměrem, jaký osa opravdu má
  const fits = async () => {
    const [w, h, shownW, shownH] = await driver.executeAsyncScript(`const done = arguments[arguments.length - 1], image = document.querySelector("[data-print-preview] image"),
    r = image.getBoundingClientRect(), i = new Image(); i.onload = () => done([i.naturalWidth, i.naturalHeight, r.width, r.height]); i.src = image.getAttribute("href");`);
    assert.ok(Math.abs(h - (w * shownH) / shownW) <= 1, `obrázek ${w} × ${h} v místě ${shownW} × ${shownH}`);
  };
  await fits();
  const href = () => driver.executeScript("return document.querySelector('[data-print-preview] image').getAttribute('href')");
  const before = await href();
  // bez nadpisu se obrázek zmenší, rozměry dál sedí
  const heading = await el(By.css("label.row input"));
  await heading.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  await driver.wait(async () => (await href()) !== before, 10000);
  await fits();
  await (await el(byText("Obrázek", "label"))).click();
  await el(By.css("[data-png-size]"));
  // Esc zavře jen okno tisku a vrátí se k ose
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[data-print-preview]"));
  await el(By.css(".scroll svg"));
  await closeModal();
});

test("země, kde pátrám: slovenské události", async () => {
  await openTool("Časová osa…");
  await driver.wait(async () => (await svgText()).includes("1. světová válka"), 5000);
  assert.ok(!(await svgText()).includes("Slovenské národní povstání"));
  await (await inModal(byText("Události…", "button"))).click();
  const slovakia = await el(By.xpath("//label[normalize-space(.)='Slovensko']/input"));
  await slovakia.click();
  await el(containing("Slovenské národní povstání", "label"));
  await (await el(byText("Hotovo", "button"))).click();
  await driver.wait(async () => (await svgText()).includes("Slovenské národní povstání"), 5000);
  await driver.executeScript("localStorage.removeItem('researchCountries')");
  await closeModal();
});

test("země, kde pátrám: jen Polsko", async () => {
  await openTool("Časová osa…");
  await el(By.css(".scroll svg"));
  await (await inModal(byText("Události…", "button"))).click();
  await (await el(By.xpath("//label[normalize-space(.)='Polsko']/input"))).click();
  await el(containing("Lednové povstání", "label"));
  await el(containing("Zrušení roboty", "label"));
  // ostatní země se odškrtnou, ať byly zaškrtnuté jakkoli
  for (const name of ["Česko", "Slovensko", "Rakousko", "Německo"]) {
    const box = await el(By.xpath(`//label[normalize-space(.)='${name}']/input`));
    if (await box.isSelected()) await box.click();
  }
  await gone(containing("Vznik Československa", "label"));
  await (await el(byText("Hotovo", "button"))).click();
  await driver.executeScript("localStorage.removeItem('researchCountries')");
  await closeModal();
});

test("země, kde pátrám: Rakousko a Německo", async () => {
  await openTool("Časová osa…");
  await el(By.css(".scroll svg"));
  await (await inModal(byText("Události…", "button"))).click();
  await gone(containing("Berlínská zeď", "label"));
  await (await el(By.xpath("//label[normalize-space(.)='Rakousko']/input"))).click();
  await el(containing("Turecké obležení Vídně", "label"));
  await gone(containing("Berlínská zeď", "label"));
  await (await el(By.xpath("//label[normalize-space(.)='Německo']/input"))).click();
  await el(containing("Berlínská zeď", "label"));
  // události Česka přibudou k nim (předchozí test nechal zaškrtnuté jen Polsko)
  const czech = await el(By.xpath("//label[normalize-space(.)='Česko']/input"));
  if (!(await czech.isSelected())) await czech.click();
  await el(containing("Vznik Československa", "label"));
  await (await el(byText("Hotovo", "button"))).click();
  await driver.executeScript("localStorage.removeItem('researchCountries')");
  await closeModal();
});

test("v tmavé podobě je osa na obrazovce tmavá", async () => {
  const paper = () => driver.executeScript("return document.querySelector('.scroll svg > rect')?.getAttribute('fill')");
  await openTool("Časová osa…");
  await el(By.css(".scroll svg"));
  const was = await driver.executeScript("const s = document.documentElement.dataset.scheme; document.documentElement.dataset.scheme = 'light'; return s");
  await driver.wait(async () => (await paper()) === "#ffffff", 5000);
  await driver.executeScript("document.documentElement.dataset.scheme = 'dark'");
  await driver.wait(async () => /^#[1-3]/.test(await paper()), 5000);
  await driver.executeScript("document.documentElement.dataset.scheme = arguments[0]", was);
  await closeModal();
});
