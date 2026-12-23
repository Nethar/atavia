// Vestavěný prohlížeč fotek: klik na fotku v jejím okně ji zvětší přes celé okno,
// přiblížení, šipky na další fotku, Esc zavře jen prohlížeč. Syntetická data.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

// Nejmenší platný obrázek PNG 1×1 (syntetická data).
const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
);
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-viewer-"));
const first = path.join(dir, "dům 1910.png");
const second = path.join(dir, "zahrada 1930.png");
writeFileSync(first, PNG);
// jiný obsah (bajt za koncem PNG): stejný soubor by se podruhé nevložil
writeFileSync(second, Buffer.concat([PNG, Buffer.from("2")]));

after(() => {
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

const viewer = By.css('[role="dialog"][aria-label="Prohlížení fotky"]');
const press = (key) => driver.actions().sendKeys(key).perform();
const state = () =>
  driver.executeScript(
    "const v = document.querySelector('.viewer'); return v ? { caption: v.querySelector('.caption').textContent, count: v.querySelector('.count')?.textContent ?? '', pct: v.querySelector('.pct').textContent } : null",
  );

async function insert(file) {
  await driver.executeScript("window.__mediaPick = arguments[0]", [file]);
  await click(byText("+ Vložit…", "button"));
  await modal();
  await (await inModal(byText("Vložit", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

test("fotka se zvětší ve vestavěném prohlížeči", async () => {
  await newTreeWithPerson();
  await insert(first);
  await insert(second);
  await el(containing("Fotky a dokumenty (2)", "h2"));

  await click(containing("dům", "button"));
  await modal();
  await (await inModal(By.css("button.image"))).click();
  await el(viewer);
  await driver.wait(async () => (await state())?.caption.startsWith("dům"), 5000, "popisek fotky");
  assert.equal((await state()).count, "1 / 2");

  // přiblížení klávesou +
  const before = (await state()).pct;
  await press("+");
  await driver.wait(async () => (await state()).pct !== before, 3000, "fotka se nepřiblížila");

  // šipka vpravo na další fotku, Esc zavře jen prohlížeč
  await press(Key.ARROW_RIGHT);
  await driver.wait(async () => (await state())?.caption.startsWith("zahrada"), 5000, "šipka nepřešla na další fotku");
  assert.equal((await state()).count, "2 / 2");
  assert.ok(await el(By.xpath("//div[contains(@class,'viewer')]//button[normalize-space(.)='Otevřít v jiném programu']")));
  await press(Key.ESCAPE);
  await gone(viewer);
  // okno fotky zůstalo otevřené a ukazuje fotku, na které prohlížení skončilo
  await el(By.xpath("//*[@aria-modal]//h2[contains(., 'zahrada')]"));
  await press(Key.ESCAPE);
  await gone(By.css("[aria-modal]"));
});
