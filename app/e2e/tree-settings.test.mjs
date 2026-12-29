// Panel „Nastavení stromu“ vpravo vedle stromu: otevře se tlačítkem ⚙ Nastavení, zůstane
// otevřený i při přepnutí na vějíř, volby boxů platí hned; Upravit rozložení je v Moje stromy ▾
// a vějíř má počet generací na liště. Data jsou syntetická.
import { after, test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, modal, newTreeWithPerson, editLayout, useApp } from "./helpers.mjs";

after(async () => {
  await driver?.executeScript("localStorage.removeItem('treeLook'); localStorage.removeItem('fanLook'); localStorage.removeItem('treeSettingsOpen')").catch(() => {});
});

useApp();

const count = async (css) => (await driver.findElements(By.css(css))).length;
const panel = By.css("aside.tree-settings");

test("panel Nastavení stromu vedle stromu i vějíře", async () => {
  await driver.executeScript("localStorage.removeItem('fanLook')");
  await newTreeWithPerson();
  await click(byText("+ Přidat otce", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Josef");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await click(By.css("[data-view=tree]"));
  // druh stromu mohl zůstat z předchozího souboru testů (třeba vějíř)
  await click(byText("Příbuzenstvo", "button"));
  await driver.wait(async () => (await count("svg g.node")) === 2, 10000);
  // ⚙ Nastavení panel zavírá a otevírá
  if (await count("aside.tree-settings")) await click(By.css("[data-tree-settings]"));
  await gone(panel);
  await click(By.css("[data-tree-settings]"));
  await el(panel);
  // volba boxů z panelu platí hned (základní → široké → základní)
  const width = () => driver.executeScript("return Number(document.querySelector('.canvas svg g.node rect.box').getAttribute('width'))");
  const setWidth = async (v) =>
    driver.executeScript("arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change', { bubbles: true }))", await el(By.css("select[data-option='box-width']")), v);
  await setWidth("normal");
  await driver.wait(async () => (await width()) === 176, 5000);
  await setWidth("wide");
  await driver.wait(async () => (await width()) > 176, 5000);
  await setWidth("normal");
  await driver.wait(async () => (await width()) === 176, 5000);
  await setWidth("auto");
  // vějíř: panel zůstane otevřený s volbami vějíře, generace na liště
  await click(byText("Vějíř", "button"));
  await el(By.xpath("//aside[contains(@class,'tree-settings')]//label[contains(., 'Tvar')]"));
  const rings = async () => driver.executeScript("return Math.max(...[...document.querySelectorAll('svg g.segment')].map((g) => Number(g.dataset.number)))");
  await click(By.css("[data-tree-settings]"));
  await gone(panel);
  await click(By.css("[data-tree-settings]"));
  await el(panel);
  await click(By.css("[data-option=blanks]"));
  await driver.wait(async () => (await rings()) === 63, 10000);
  await click(By.xpath("//span[contains(@class,'stepper')]//button[normalize-space(.)='+']"));
  await driver.wait(async () => (await rings()) === 127, 10000);
  await click(By.css("[data-option=blanks]"));
  // zpět na strom: Upravit rozložení z nabídky Moje stromy
  await click(byText("Příbuzenstvo", "button"));
  await driver.wait(async () => (await count("svg g.node")) === 2, 10000);
  // šikmé spojnice zůstanou šikmé i po Upravit rozložení
  await driver.executeScript(
    "arguments[0].value = 'slanted'; arguments[0].dispatchEvent(new Event('change', { bubbles: true }))",
    await el(By.css("select[data-option='connectors']")),
  );
  await editLayout();
  await el(byText("Hotovo", "button"));
  const edges = () => driver.executeScript("return [...document.querySelectorAll('svg path.edge')].map((p) => p.getAttribute('d'))");
  await driver.wait(async () => (await edges()).length > 0, 10000, "spojnice se nevykreslily");
  const d = await edges();
  assert.ok(d.every((x) => x.includes("L") && !x.includes("V")), JSON.stringify(d));
  await click(byText("Hotovo", "button"));
  await el(By.css("[data-tree-settings]"));
});
