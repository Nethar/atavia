// Vějířový graf předků: přepínač u stromu, přenesení na předka, tisk a export.
import { after, test } from "node:test";
import { assert, By, byText, click, clickSvg, containing, driver, el, gone, inModal, modal, Key, newTreeWithPerson, settled, treeLook, ancestorsTree, useApp } from "./helpers.mjs";

// vějíř zůstává jako zvolený druh stromu v úložišti programu, nesmí ovlivnit další soubory testů
after(async () => {
  await driver?.executeScript("localStorage.removeItem('treeLook')").catch(() => {});
});

useApp();

/** Přidá k zobrazené osobě rodiče tlačítkem na kartě. */
async function addParent(button, given) {
  await click(byText(button, "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

const filled = async () => (await driver.findElements(By.css("svg g.segment"))).length;

const findInput = By.css("[data-tree-find] input");
/** Posun a přiblížení vějíře. */
const plane = () => driver.executeScript("return document.querySelector('svg g.segment').parentNode.getAttribute('transform')");

test("vějířový graf ukáže předky a přenese se na ně", async () => {
  await newTreeWithPerson();
  await addParent("+ Přidat otce", "Josef");
  await addParent("+ Přidat matku", "Marie");
  await click(byText("Strom", "button"));
  await click(byText("Vějíř", "button"));
  // Jan uprostřed, otec a matka v prvním mezikruží
  await driver.wait(async () => (await filled()) === 3, 10000);
  const father = await el(By.css('svg g.segment[data-number="2"]'));
  assert.match(await father.getText(), /Josef/);
  // prarodiče chybí: kreslí se jen známí předkové, prázdné výseče ne
  assert.equal((await driver.findElements(By.css("svg g.segment"))).length, 3);

  // Ctrl+F nabízí jen osoby z vějíře; výběr posune plochu, výseč zabliká a zůstane označená
  await settled();
  const before = await plane();
  await driver.actions().keyDown(Key.CONTROL).sendKeys("f").keyUp(Key.CONTROL).perform();
  await (await el(findInput)).sendKeys("nikdo");
  await el(By.css("[data-tree-find] .none"));
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(findInput);
  await click(By.css("[data-tree-find-open]"));
  await (await el(findInput)).sendKeys("mari");
  await driver.wait(async () => (await driver.findElements(By.css("[data-tree-find] li"))).length === 1, 5000);
  await (await el(findInput)).sendKeys(Key.ENTER);
  await gone(findInput);
  await el(By.css('path.flash[data-flash="3"]'));
  await el(By.css('svg g.segment.picked[data-number="3"]'));
  await settled();
  assert.notEqual(await plane(), before, "vějíř se posunul k výseči");
  assert.equal(await filled(), 3, "vějíř se nepřestavěl");
  // pravé tlačítko na pozadí
  const svg = await el(By.css(".canvas > svg"));
  const r = await svg.getRect();
  await driver.actions().move({ origin: svg, x: Math.round(-r.width / 2 + 12), y: Math.round(-r.height / 2 + 12) }).contextClick().perform();
  await click(containing("Najít ve vějíři…", "button"));
  await el(findInput);
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(findInput);

  // klik na otce ho jen označí, Strom odsud přestaví vějíř na něj (rodiče nemá)
  await clickSvg(await father.findElement(By.css("path")));
  await el(By.css("svg g.segment.picked"));
  assert.equal(await filled(), 3);
  // klik mimo vějíř označení zruší, druhý klik na osobu ho vrátí
  const again = await driver.executeScript("return document.querySelector('svg g.segment.picked').dataset.number");
  const corner = await driver.executeScript("const s = document.querySelector('.canvas svg').getBoundingClientRect(); return { x: Math.round(s.left + 15), y: Math.round(s.top + s.height / 2) };");
  await driver.actions().move(corner).click().perform();
  await gone(By.css("[data-tree-from]"));
  await clickSvg(await el(By.css(`svg g.segment[data-number="${again}"] text`)));
  await click(By.css("[data-tree-from]"));
  await driver.wait(async () => (await filled()) === 1, 10000);
  assert.match(await (await el(By.css('svg g.segment[data-number="1"]'))).getText(), /Josef/);
  await el(containing("nemá zapsané žádné předky"));
});

test("barvy podle země narození a tisk vějíře", async () => {
  await treeLook();
  const colors = await el(By.xpath("//label[contains(., 'Barvy')]/select"));
  // výběr položky přímo (psaní do výběru by se spletlo s „podle linie“)
  await driver.executeScript("arguments[0].value = 'country'; arguments[0].dispatchEvent(new Event('change'))", colors);
  await el(containing("neuvedeno"));
  await click(byText("Tisk a export…", "button"));
  await modal();
  const title = await inModal(By.css("input"));
  assert.match(await title.getAttribute("value"), /Vějířový graf předků/);
  // portréty se ve vějíři nekreslí
  assert.equal((await driver.findElements(containing("Portréty"))).length, 0);
  await (await inModal(By.css("header button.close"))).click();
  await gone(By.css("[aria-modal]"));
  // zpět na běžný strom
  await ancestorsTree();
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length > 0, 10000);
});
