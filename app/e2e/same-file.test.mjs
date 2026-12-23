// Soubor, který už v rodokmenu je: okno vložení to napíše a použije se ten samý, u téže
// osoby se nepřidá nic a u pramene hláška zůstane pod snímkem až do zavření okna.
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

// Nejmenší platný obrázek PNG 1×1 (syntetická data).
const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
);
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-same-"));
const file = (name, extra) => {
  const p = path.join(dir, name);
  writeFileSync(p, Buffer.concat([PNG, Buffer.from(extra)]));
  return p;
};
const photo = file("svatba.png", "a");
const copy = file("IMG_0001.png", "a");
const other = file("chalupa.png", "b");
const otherCopy = file("chalupa kopie.png", "b");

const pick = (paths) => driver.executeScript("window.__mediaPick = arguments[0]", paths);
const top = async () => (await driver.findElements(By.css("[aria-modal]"))).at(-1);
const inTop = (locator, timeout = 10000) =>
  driver.wait(async () => {
    try {
      return await (await top()).findElement(locator);
    } catch (e) {
      if (/NoSuchElement|StaleElement/.test(e.name) || !(await top())) return false;
      throw e;
    }
  }, timeout);
const button = (text) => By.xpath(`.//button[normalize-space(.)='${text}']`);
const noteText = async (re) =>
  driver.wait(async () => {
    try {
      const notes = await driver.findElements(By.css("p.same"));
      const texts = await Promise.all(notes.map((n) => n.getText()));
      return texts.find((t) => re.test(t)) ?? false;
    } catch (e) {
      if (e.name === "StaleElementReferenceError") return false;
      throw e;
    }
  }, 10000, `chybí hláška ${re}`);

test("stejná fotka u téže osoby se nepřidá, dvojí výběr se vloží jednou", async () => {
  // předchozí testy mohly nechat zapnuté vkládání odkazem
  await driver.executeScript('localStorage.removeItem("atavia.media")');
  await newTreeWithPerson();
  await pick([photo]);
  await click(byText("+ Vložit…", "button"));
  await modal();
  await (await inTop(button("Vložit"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Fotky a dokumenty (1)", "h2"));

  await pick([copy, other, otherCopy]);
  await click(byText("+ Vložit…", "button"));
  await modal();
  await noteText(/^Tahle fotka už tu je, podruhé se nepřidá\.$/);
  await noteText(/^Stejný soubor je v seznamu už výš/);
  await (await inTop(button("Vložit"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Fotky a dokumenty (2)", "h2"));

  // není co vložit: jen Zavřít
  await pick([copy]);
  await click(byText("+ Vložit…", "button"));
  await modal();
  await noteText(/už tu je/);
  assert.equal((await (await top()).findElements(button("Vložit"))).length, 0);
  await (await inTop(button("Zavřít"))).click();
  await gone(By.css("[aria-modal]"));
});

test("u jiné osoby se použije ta samá fotka", async () => {
  await click(byText("+ Přidat otce", "button"));
  await (await inTop(By.css('input[placeholder="Jméno"]'))).sendKeys("Josef");
  await (await inTop(button("Přidat"))).click();
  await gone(By.css("[aria-modal]"));
  await click(By.xpath("//section[contains(@class,'person') or contains(@class,'family') or contains(@class,'relatives')]//button[contains(., 'Josef')]"));
  await el(containing("Josef", "h1"));
  await pick([copy]);
  await click(byText("+ Vložit…", "button"));
  await modal();
  const text = await noteText(/už v rodokmenu je \(/);
  assert.match(text, /použije se ta samá/);
  await (await inTop(button("Vložit"))).click();
  await gone(By.css("[aria-modal]"));
  // název zůstal z první fotky a fotku mají dvě osoby
  await el(By.xpath("//section[contains(@class,'media')]//*[normalize-space(.)='svatba']"));
  await el(By.xpath("//section[contains(@class,'media')]//*[normalize-space(.)='👥 2']"));
});

test("u pramene hláška zůstane do zavření okna", async () => {
  await click(byText("Upravit", "button"));
  await modal();
  await (await inTop(By.xpath(".//select[option[normalize-space(.)='+ Přidat událost…']]"))).sendKeys("Narození");
  await (await inTop(By.css("input.date"))).sendKeys("3.2.1860");
  await (await inTop(By.css('input[placeholder="Místo"]'))).sendKeys("Zhoř");
  await (await inTop(button("+ Pramen"))).click();
  await el(containing("Nový pramen", "h2"));
  await (await inTop(By.css('input[placeholder^="např. Matrika"]'))).sendKeys("Matrika N Zhoř 1843–1890");
  await (await inTop(button("Uložit"))).click();
  await gone(containing("Nový pramen", "h2"));
  await pick([copy]);
  await (await inTop(By.css('[data-drop-target="citation"] button.link'))).click();
  await noteText(/už v rodokmenu je \(.*Josef/);
  await driver.sleep(4000);
  await noteText(/už v rodokmenu je \(.*Josef/);
  // podruhé k témuž zápisu
  await pick([copy]);
  await (await inTop(By.css('[data-drop-target="citation"] button.more'))).click();
  await noteText(/už tu je/);
  assert.equal((await (await top()).findElements(By.css('[data-drop-target="citation"] button.img'))).length, 1);
  await (await inTop(By.xpath(".//footer//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));
  assert.equal((await driver.findElements(By.css("p.same"))).length, 0);
});
