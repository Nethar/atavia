// Mapa: místa se souřadnicemi, osoby u místa, místa bez souřadnic. Data jsou syntetická.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, useApp, newTree } from "./helpers.mjs";
import { closeModal, openTool } from "./search-data.mjs";

useApp();

async function addResidence(place, from) {
  await click(byText("Upravit", "button"));
  await modal();
  const section = await inModal(By.css('.periods[data-kind="residence"]'));
  await (await section.findElement(byText("+ Přidat", "button"))).click();
  const rows = await section.findElements(By.css(".row:not(.second)"));
  const row = rows[rows.length - 1];
  await (await row.findElement(By.css("input.main"))).sendKeys(place);
  const dates = await section.findElements(By.css(".row.dates"));
  await (await dates[dates.length - 1].findElement(By.css('input[aria-label="Datum"]'))).sendKeys(from);
  const save = await inModal(byText("Zavřít", "button"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' }); arguments[0].click()", save);
  await gone(By.css("[aria-modal]"));
}

test("rodokmen s bydlišti", async () => {
  await newTree();
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Marie");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Mapová");
  await (await inModal(By.xpath(".//label[contains(., 'žena')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Marie Mapová", "h1"));
  await addResidence("Olomouc", "1950");
  await addResidence("Zlín", "1970");
});

test("mapa bez souřadnic", async () => {
  // bez podkladu z internetu: testy nic nestahují
  await driver.executeScript("localStorage.setItem('mapOnline', '0')");
  await openTool("Mapa…");
  const online = await inModal(By.xpath('.//label[contains(., "podklad z internetu")]/input'));
  if (await online.isSelected()) await online.click();
  await el(containing("Žádné místo zatím nemá souřadnice"));
  await el(containing("2 události jsou v místech bez souřadnic"));
  // místo bez souřadnic otevře rovnou Správu míst s tímto místem
  await (await inModal(By.xpath('.//ul[contains(@class, "missing")]//button[normalize-space(.)="Zlín"]'))).click();
  const places = await el(By.css('[aria-modal][aria-label="Správa míst"]'));
  await driver.wait(async () => {
    const [name] = await places.findElements(By.css("h2.title"));
    return name !== undefined && (await name.getText()) === "Zlín";
  }, 10000);
  await (await places.findElement(By.css("header button.close"))).click();
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 1, 5000);
  // odkaz „Správě míst“ přímo ve větě
  await (await inModal(By.xpath('.//p[contains(., "bez souřadnic (doplníte je ve")]/button[normalize-space(.)="Správě míst"]'))).click();
  await el(By.css('[aria-modal][aria-label="Správa míst"]'));
  await (await el(By.css('[aria-modal][aria-label="Správa míst"] header button.close'))).click();
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 1, 5000);
  await closeModal();
});

test("místa se souřadnicemi a stěhování", async () => {
  await openTool("Správa míst…");
  for (const [name, coords] of [["Olomouc", "49.594, 17.251"], ["Zlín", "49.226, 17.667"]]) {
    await (await inModal(By.xpath(`.//ul[@role="listbox"]//button[.//span[normalize-space(.)="${name}"]]`))).click();
    await driver.wait(async () => (await (await inModal(By.css("h2.title"))).getText()) === name, 5000);
    // souřadnice jsou na kartě Poloha (místo bez souřadnic ji má otevřenou)
    await (await inModal(By.id("place-coords"))).sendKeys(coords);
  }
  // rozepsané souřadnice se uloží přepnutím místa a zavřením okna
  await closeModal();

  await openTool("Mapa…");
  await el(containing("2 místa na mapě, 1 osoba se stěhovala"));
  assert.equal((await driver.findElements(By.css(".map circle.place"))).length, 2);
  assert.equal((await driver.findElements(By.css(".map line.path"))).length, 1);
  // tile se nestahují, když je podklad vypnutý
  assert.equal((await driver.findElements(By.css(".map img.tile"))).length, 0);
  // skutečné klepnutí myší (stisk a puštění), ne jen umělá událost click
  await (await el(By.css('.map circle[aria-label="Zlín"]'))).click();
  await el(containing("Zlín", "h3"));
  await el(containing("Marie Mapová", "button"));
  await closeModal();
});

test("posuvník roku", async () => {
  await openTool("Mapa…");
  await el(containing("2 místa na mapě"));
  // rok 1960: Marie už bydlela v Olomouci, do Zlína se ještě nepřestěhovala
  await driver.executeScript(`
    const r = document.querySelector('input[aria-label="Rok"]');
    r.value = "1960";
    r.dispatchEvent(new Event("input", { bubbles: true }));
  `);
  await driver.wait(async () => (await (await el(By.css('[data-testid="map-year"]'))).getText()) === "1960", 5000);
  await driver.wait(async () => (await driver.findElements(By.css(".map circle.place"))).length === 1, 5000);
  assert.equal((await driver.findElements(By.css(".map line.path"))).length, 0);
  // okno ± 10 let kolem roku 1970: Olomouc (1950) zmizí, zůstane jen Zlín
  await driver.executeScript(`
    const r = document.querySelector('input[aria-label="Rok"]');
    r.value = "1970";
    r.dispatchEvent(new Event("input", { bubbles: true }));
    const s = document.querySelector('select[aria-label="Rozsah"]');
    s.value = "10";
    s.dispatchEvent(new Event("change", { bubbles: true }));
  `);
  await driver.wait(async () => (await driver.findElements(By.css(".map circle.place"))).length === 1, 5000);
  await el(By.css('.map circle[aria-label="Zlín"]'));
  // zpět na „i dřívější“: do roku 1970 obě místa
  await driver.executeScript(`
    const s = document.querySelector('select[aria-label="Rozsah"]');
    s.value = "0";
    s.dispatchEvent(new Event("change", { bubbles: true }));
  `);
  await driver.wait(async () => (await driver.findElements(By.css(".map circle.place"))).length === 2, 5000);
  // vypnutím posuvníku se vrátí všechna místa
  await (await inModal(By.xpath('.//label[contains(., "do roku")]/input'))).click();
  await driver.wait(async () => (await driver.findElements(By.css(".map circle.place"))).length === 2, 5000);
  await closeModal();
});

test("přiblížení a oddálení mapy", async () => {
  await openTool("Mapa…");
  await el(containing("2 místa na mapě"));
  // vzdálenost Olomouce a Zlína v pixelech: při přiblížení o stupeň se zdvojnásobí
  const gap = () =>
    driver.executeScript(`
      const c = [...document.querySelectorAll(".map circle.place")];
      return Math.hypot(c[0].cx.baseVal.value - c[1].cx.baseVal.value, c[0].cy.baseVal.value - c[1].cy.baseVal.value);
    `);
  const settle = () => new Promise((r) => setTimeout(r, 400));
  const start = await gap();
  assert.ok(start > 0);
  await click(By.css('.map .zoom button[title="Přiblížit"]'));
  await settle();
  const zoomedIn = await gap();
  assert.ok(Math.abs(zoomedIn / start - 2) < 0.05, `po + ${zoomedIn}, předtím ${start}`);
  await click(By.css('.map .zoom button[title="Oddálit"]'));
  await click(By.css('.map .zoom button[title="Oddálit"]'));
  await settle();
  const zoomedOut = await gap();
  assert.ok(Math.abs(zoomedOut / start - 0.5) < 0.05, `po −− ${zoomedOut}, předtím ${start}`);
  // kolečko myši nad mapou přibližuje
  await driver.executeScript(`
    const m = document.querySelector(".map");
    const r = m.getBoundingClientRect();
    m.dispatchEvent(new WheelEvent("wheel", { deltaY: -100, clientX: r.left + r.width / 2, clientY: r.top + r.height / 2, bubbles: true, cancelable: true }));
  `);
  await settle();
  const wheeled = await gap();
  assert.ok(Math.abs(wheeled / zoomedOut - 2) < 0.05, `po kolečku ${wheeled}, předtím ${zoomedOut}`);
  await closeModal();
});

test("jen vybraná osoba", async () => {
  // dítě vybrané osoby žije jinde: v celém rodokmenu je jeho místo také, u vybrané osoby ne
  await click(containing("Přidat dítě", "button"));
  await modal();
  const given = await inModal(By.css('input[placeholder="Jméno"]'));
  await given.clear();
  await given.sendKeys("Petr");
  await (await inModal(By.css('input[placeholder="Místo"]'))).sendKeys("Zlín");
  await (await inModal(By.xpath(".//label[contains(., 'muž')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("2 z 2 osob"));
  // vybrané je dítě, které má jen Zlín
  await click(By.xpath('//*[contains(@class, "person") or self::li]//button[contains(., "Petr")]'));
  await el(containing("Petr", "h1"));
  await openTool("Mapa…");
  await el(containing("2 místa na mapě"));
  await (await inModal(By.css('select[aria-label="Osoby"] option[value="self"]'))).click();
  await el(containing("1 místo na mapě"));
  await el(By.css('.map circle[aria-label="Zlín"]'));
  assert.equal((await driver.findElements(By.css(".map circle.place"))).length, 1);
  await closeModal();
});

test("místa podle počtu použití", async () => {
  const names = () => driver.executeScript(`return [...document.querySelectorAll('[aria-modal] ul[role="listbox"] .name')].map((n) => n.textContent)`);
  await openTool("Správa míst…");
  await inModal(By.css('ul[role="listbox"] button'));
  assert.deepEqual(await names(), ["Olomouc", "Zlín"]);
  const box = await inModal(By.css("input[data-option='by-count']"));
  await box.click();
  await driver.wait(async () => (await names())[0] === "Zlín", 5000);
  assert.deepEqual(await names(), ["Zlín", "Olomouc"]);
  await box.click();
  await driver.wait(async () => (await names())[0] === "Olomouc", 5000);
  await closeModal();
});
