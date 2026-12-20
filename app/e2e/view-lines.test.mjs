// Uložená zobrazení: vlastní čáry mezi boxy a vzhled boxu (rámeček, písmo) jako v Ancestry 1.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, modal, newTreeWithPerson, useApp, newEmptyTree } from "./helpers.mjs";

useApp();

const count = async (css) => (await driver.findElements(By.css(css))).length;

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

test("vlastní čára mezi boxy a barva rámečku boxu", async () => {
  await newTreeWithPerson();
  await click(byText("+ Přidat matku", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Marie");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await newEmptyTree("Čáry");
  await dragToView("Marie", -200, -40);
  await driver.wait(async () => (await count("svg g.node")) === 1, 10000);
  await dragToView("Testovací Jan", 200, 40);
  await driver.wait(async () => (await count("svg g.node")) === 2, 10000);

  // čára z lišty u boxu: Spojit čárou…, klik na druhý box, tvar čáry
  // klik do prázdné části plochy (uprostřed může být lišta vybrané osoby)
  await driver.actions().move({ origin: await el(By.css(".views svg")), x: 0, y: -150 }).click().perform();
  const nodeDown = (i) =>
    driver.executeScript(
      "const g = document.querySelectorAll('svg g.node')[arguments[0]];" +
        "g.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 }));" +
        "document.querySelector('.views svg').dispatchEvent(new PointerEvent('pointerup', { bubbles: true, button: 0 }));",
      i,
    );
  await nodeDown(0);
  await click(byText("Spojit čárou…", "button"));
  await el(containing("Klikněte na box nebo komentář"));
  await nodeDown(1);
  await click(byText("Dvakrát lomená (vodorovně)", "button"));
  await driver.wait(async () => (await count("svg path.edge.manual")) === 1, 10000);
  await el(By.css("svg path.edge.manual.selected"));

  // barva vybrané čáry
  await click(byText("Barva ▾", "button"));
  await click(By.css('button[aria-label="Čára: Červená"]'));
  await driver.wait(
    async () => (await driver.executeScript("return document.querySelector('svg path.edge.manual').style.stroke")) !== "",
    10000,
  );

  // rámeček boxů (Barva je v liště nad výběrem)
  await driver.actions().keyDown(Key.CONTROL).sendKeys("a").keyUp(Key.CONTROL).perform();
  await click(byText("Barva ▾", "button"));
  await click(By.css('button[aria-label="Rámeček: Modrá"]'));
  await driver.wait(
    async () => (await driver.executeScript("return [...document.querySelectorAll('svg g.node rect.box')].some((r) => r.style.stroke !== '')")) === true,
    10000,
  );

  // Delete u vybrané čáry ji smaže, boxy zůstanou
  await driver.executeScript(
    "document.querySelector('svg path.hit').dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, button: 0 }))",
  );
  await el(By.css("svg path.edge.manual.selected"));
  await driver.actions().sendKeys(Key.DELETE).perform();
  await driver.wait(async () => (await count("svg path.edge.manual")) === 0, 10000);
  assert.equal(await count("svg g.node"), 2);
  await click(byText("Karta osoby", "button"));
});
