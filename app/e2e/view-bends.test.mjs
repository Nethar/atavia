// Uložená zobrazení: ruční posun zlomu čáry k dětem a jeho vrácení dvojklikem.
import { test } from "node:test";
import { assert, By, Key, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp, newEmptyTree } from "./helpers.mjs";

useApp();

const count = async (css) => (await driver.findElements(By.css(css))).length;

/** Přetáhne osobu ze seznamu vlevo na plochu zobrazení (posun od středu plochy). */
async function dragToView(name, dx, dy) {
  const item = await el(containing(name, "button"));
  const canvas = await el(By.css(".views svg"));
  await driver
    .actions()
    .move({ origin: item })
    .press()
    .move({ origin: item, x: 20, y: 5, duration: 100 })
    .move({ origin: canvas, x: dx, y: dy, duration: 300 })
    .release()
    .perform();
}

/** Svislá poloha vodorovné čáry k dětem (z cesty `M… V barY …`). */
async function barY() {
  const d = await driver.executeScript(
    "return [...document.querySelectorAll('.views svg path.edge:not(.union)')].map((p) => p.getAttribute('d')).join('|')",
  );
  const m = /V(-?[\d.]+)/.exec(d);
  assert.ok(m, `čára k dětem chybí: ${d}`);
  return Number(m[1]);
}

test("zlom čáry k dětem jde posunout a vrátit", async () => {
  await newTreeWithPerson();
  await click(byText("+ Přidat matku", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Marie");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await newEmptyTree("Zlomy");

  await dragToView("Marie", -100, -160);
  await driver.wait(async () => (await count("svg g.node")) === 1, 10000);
  await dragToView("Testovací Jan", 100, 160);
  await driver.wait(async () => (await count("svg g.node")) === 2, 10000);

  // zrušit výběr: lišta u vybraného boxu by v úzkém okně mohla zakrýt úchyt zlomu
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css(".float-bar"));
  const handle = await el(By.css("svg circle.bend.y"));
  const before = await barY();
  await driver.actions().move({ origin: handle }).press().move({ origin: handle, x: 0, y: -40, duration: 300 }).release().perform();
  await el(By.css("svg circle.bend.y.moved"));
  const after = await barY();
  assert.ok(after < before - 10, `zlom se neposunul: ${before} → ${after}`);

  // posun se uložil do zobrazení (zůstane i po přepnutí na kartu a zpět)
  await click(byText("Karta osoby", "button"));
  await click(byText("Strom", "button"));
  await driver.wait(async () => (await count("svg circle.bend.y.moved")) === 1, 10000);

  await driver.actions().doubleClick(await el(By.css("svg circle.bend.y"))).perform();
  await driver.wait(async () => (await count("svg circle.bend.y.moved")) === 0, 10000);
  assert.equal(await barY(), before);
  await click(byText("Karta osoby", "button"));
});
