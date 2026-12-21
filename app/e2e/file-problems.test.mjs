// Soubory, se kterými by se dalo uvíznout: poškozený soubor se nesmí tvářit jako chráněný
// heslem a soubor jen pro čtení program pozná hned při otevření. Syntetická data.
import { after, test } from "node:test";
import { spawn } from "node:child_process";
import { chmodSync, mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, containing, driver, el, exe, gone, newTreeWithPerson, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-"));

after(async () => {
  await driver?.executeScript("localStorage.removeItem('recentFiles'); localStorage.removeItem('openLastOnStart');").catch(() => {});
  await driver
    ?.executeAsyncScript(
      "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('close_tree', {}).then(() => done(), () => done());",
    )
    .catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
});

useApp();

/** Otevře soubor jako poklepáním v průzkumníku (předá ho běžícímu programu). */
const openFromExplorer = (file) => spawn(exe, [file], { stdio: "ignore" });

test("soubor s nulami místo obsahu nabídne zálohy, ne heslo", async () => {
  await el(byText("Nový rodokmen", "button"));
  const file = path.join(dir, "Nuly.atavia");
  writeFileSync(file, Buffer.alloc(8192));
  openFromExplorer(file);
  await el(By.css('[role="dialog"][aria-label="Rodokmen je poškozený"]'), 20000);
  assert.equal((await driver.findElements(By.css("form.password"))).length, 0, "program se neptá na heslo");
  await (await el(By.css('[role="dialog"] button.close'))).click();
  await gone(By.css('[role="dialog"]'));
});

test("u zadání hesla jde obnovit ze zálohy", async () => {
  // soubor s náhodným začátkem a celými stránkami vypadá jako zaheslovaný
  const file = path.join(dir, "Náhodný.atavia");
  const bytes = Buffer.alloc(4096);
  for (let i = 0; i < bytes.length; i++) bytes[i] = (i * 73 + 41) % 251;
  writeFileSync(file, bytes);
  openFromExplorer(file);
  await el(By.css("form.password"), 20000);
  await (await el(byText("Obnovit ze zálohy…", "button"))).click();
  await el(By.css('[role="dialog"][aria-label="Rodokmen je poškozený"]'));
  await (await el(By.css('[role="dialog"] button.close'))).click();
  await gone(By.css('[role="dialog"]'));
});

test("rodokmen jen pro čtení program pozná a nabídne uložit jinam", { skip: process.getuid?.() === 0 }, async () => {
  await newTreeWithPerson();
  const file = await driver.executeScript("return JSON.parse(localStorage.getItem('recentFiles') || '[]')[0]?.path");
  await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('close_tree', {}).then(() => done(), () => done());",
  );
  chmodSync(file, 0o444);
  try {
    openFromExplorer(file);
    await el(containing("Do tohoto souboru nejde zapisovat"), 20000);
    await el(byText("Uložit jinam…", "button"));
  } finally {
    chmodSync(file, 0o644);
  }
});

test("po pádu při otevírání se poslední rodokmen sám znovu neotevře", async () => {
  // bez naposledy otevřených rodokmenů (předchozí test jeden otevřel): po spuštění úvodní obrazovka
  await driver.executeScript("localStorage.removeItem('recentFiles')");
  await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('close_tree', {}).then(() => done(), () => done());",
  );
  // jako by minulé spuštění spadlo uprostřed samočinného otevírání
  await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('opening_mark', { path: '/neexistuje/Padající.atavia', simulateCrash: true }).then(() => done(), () => done());",
  );
  await driver.navigate().refresh();
  await el(containing("Minule se program při otevírání rodokmenu „Padající.atavia“ ukončil"), 20000);
  // značka se spotřebovala: další spuštění už nic nehlásí; znovu načtené okno téhož
  // běžícího programu (značka s vlastním číslem procesu) se za pád nepovažuje
  await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('opening_mark', { path: '/neexistuje/Padající.atavia' }).then(() => done(), () => done());",
  );
  await driver.navigate().refresh();
  await el(byText("Nový rodokmen", "button"));
  await new Promise((r) => setTimeout(r, 1000));
  assert.equal((await driver.findElements(containing("Minule se program"))).length, 0);
});
