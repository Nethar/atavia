// Uložená zobrazení: přetažení osoby ze seznamu a výběry podle druhu.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp, newEmptyTree } from "./helpers.mjs";

useApp();

const count = async (css) => (await driver.findElements(By.css(css))).length;

/** Přetáhne osobu ze seznamu vlevo na plochu zobrazení. */
async function dragToView(name, dx) {
  const item = await el(containing(name, "button"));
  const canvas = await el(By.css(".views svg"));
  await driver
    .actions()
    .move({ origin: item })
    .press()
    .move({ origin: item, x: 20, y: 5, duration: 100 })
    .move({ origin: canvas, x: dx, y: 0, duration: 300 })
    .release()
    .perform();
}

test("přetažení osob ze seznamu a výběry v zobrazení", async () => {
  await newTreeWithPerson();
  await click(byText("+ Přidat matku", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Marie");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await newEmptyTree("Přetahování");

  await dragToView("Testovací Jan", -150);
  await driver.wait(async () => (await count("svg g.node")) === 1, 10000);
  await dragToView("Marie", 150);
  await driver.wait(async () => (await count("svg g.node")) === 2, 10000);
  // spojnice matka – syn se nakreslí sama
  assert.ok((await count("svg path.edge")) >= 1);
  // tažení osobu v seznamu nevybralo (karta pořád patří Janovi)
  await el(By.css("aside button.active"));

  // výběry jsou v nabídce pravého tlačítka na prázdné ploše
  const pick = async (label) => {
    await driver.actions().move({ origin: await el(By.css(".views svg")), x: 0, y: -150 }).contextClick().perform();
    await click(byText(`Vybrat: ${label}`, "button"));
  };
  await pick("Muži");
  await driver.wait(async () => (await count("svg g.node.selected")) === 1, 5000);
  await pick("Obrátit výběr");
  await driver.wait(async () => (await count("svg g.node.selected.Female")) === 1, 5000);
  await pick("Žijící");
  await driver.wait(async () => (await count("svg g.node.selected")) === 2, 5000);
  await pick("Nic");
  await driver.wait(async () => (await count("svg g.node.selected")) === 0, 5000);
  await click(byText("Karta osoby", "button"));
});
