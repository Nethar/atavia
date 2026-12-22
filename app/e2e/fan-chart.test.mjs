// Vějířový graf předků: přepínač u stromu, přenesení na předka, tisk a export.
import { after, test } from "node:test";
import { assert, By, byText, click, clickSvg, containing, driver, el, gone, inModal, modal, newTreeWithPerson, treeLook, ancestorsTree, useApp } from "./helpers.mjs";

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

  // klik na otce ho jen označí, Strom odsud přestaví vějíř na něj (rodiče nemá)
  await clickSvg(await father.findElement(By.css("path")));
  await el(By.css("svg g.segment.picked"));
  assert.equal(await filled(), 3);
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
