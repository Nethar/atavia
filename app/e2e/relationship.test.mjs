// Přehledy → Vztah dvou osob…: otevře Příbuzní a vztahy rovnou na záložce se vztahem,
// první je vybraná osoba a obě jdou změnit. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, menu, modal, newTree, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-relationship-"));
const ged = path.join(dir, "rodina.ged");
const saved = path.join(dir, "Rodina.atavia");
// děd Adam, jeho synové Bedřich a Cyril, Bedřichův syn David; Emil s nikým spojený není
const person = (n, given, ...links) => [`0 @I${n}@ INDI`, `1 NAME ${given} /Zkušební/`, "1 SEX M", ...links];
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    ...person(1, "Adam", "1 FAMS @F1@"),
    ...person(2, "Bedřich", "1 FAMC @F1@", "1 FAMS @F2@"),
    ...person(3, "Cyril", "1 FAMC @F1@"),
    ...person(4, "David", "1 FAMC @F2@"),
    ...person(5, "Emil"),
    "0 @F1@ FAM", "1 HUSB @I1@", "1 CHIL @I2@", "1 CHIL @I3@",
    "0 @F2@ FAM", "1 HUSB @I2@", "1 CHIL @I4@",
    "0 TRLR",
  ].join("\n") + "\n",
);

after(async () => {
  await driver?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');").catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );
const slot = (which) => inModal(By.css(`[data-slot='${which}']`));
// textContent: getText oříznutelné jméno (overflow: hidden) vynechá
const slotText = async (which) => (await slot(which)).getAttribute("textContent");
const pick = async (given) => (await inModal(By.xpath(`.//div[contains(@class,'pick')]//li/button[contains(normalize-space(.), ${JSON.stringify(given)})]`))).click();
const answer = (name, relation) => inModal(By.xpath(`.//p[contains(normalize-space(.), ${JSON.stringify(`${name} je ${relation}`)})]`));
const close = async () => {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
};

test("nabídka otevře vztah vybrané osoby a obě osoby jdou změnit", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Rodina' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(normalize-space(.), 'David')]"));
  await el(containing("David Zkušební", "h1"));

  await menu("Přehledy", "Vztah dvou osob…");
  assert.equal(await (await inModal(By.css(".tabs button.on"))).getText(), "Vztah k jiné osobě");
  assert.match(await slotText("first"), /David Zkušební/);
  assert.match(await slotText("other"), /nevybraná/);
  assert.equal(await (await slot("other")).getAttribute("aria-pressed"), "true");

  await pick("Cyril");
  await answer("Cyril Zkušební", "strýc");
  await answer("David Zkušební", "synovec");

  // první osoba se změní, druhá zůstane
  await (await slot("first")).click();
  await pick("Adam");
  await answer("Cyril Zkušební", "syn");
  assert.match(await slotText("first"), /Adam Zkušební/);
  await inModal(containing("Příbuzní a vztahy: Adam Zkušební"));

  // druhá osoba se v seznamu pro první nenabízí
  assert.equal((await driver.findElements(By.xpath("//*[@aria-modal]//div[contains(@class,'pick')]//li/button[contains(., 'Cyril')]"))).length, 0);

  await pick("Emil");
  await inModal(containing("nijak spojené nejsou"));
  await close();
});

test("cesta se dá z nabídky uložit do Mých stromů", async () => {
  await menu("Přehledy", "Vztah dvou osob…");
  await pick("Bedřich");
  await answer("Bedřich Zkušební", "otec");
  await (await inModal(byText("Uložit jako zobrazení", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Vztah: David Zkušební a Bedřich Zkušební"));
});

test("v prázdném rodokmenu okno řekne, že chybí první osoba", async () => {
  // okno první osoby se zavře bez uložení, takže v rodokmenu nikdo není
  await newTree();
  await modal();
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
  await menu("Přehledy", "Vztah dvou osob…");
  await inModal(containing("Vyberte první osobu"));
  await close();
});
