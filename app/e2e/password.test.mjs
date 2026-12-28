// Heslo k rodokmenu: nastavení v nabídce Soubor, uložení zašifrovaného
// rodokmenu a jeho otevření jen se správným heslem.
import { test } from "node:test";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, byText, click, containing, driver, el, exe, gone, inModal, newTreeWithPerson, By, useApp, menu } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-heslo-"));
const file = path.join(dir, "Tajný rodokmen.atavia");

useApp();

async function openDialog() {
  await menu("Rodokmen", "Heslo k rodokmenu…");
  // upozornění, že zapomenuté heslo nejde obnovit
  await el(containing("Zapomenuté heslo nejde nijak obnovit"));
}

/** Stav formuláře s heslem po otevření souboru: délka zadaného hesla, tlačítka, hláška. */
function formState() {
  return driver.executeScript(
    "const f = document.querySelector('form.password'); if (!f) return 'formulář není';" +
      "const i = f.querySelector('input[type=password]');" +
      "const b = [...f.querySelectorAll('button')].map((x) => x.textContent.trim() + (x.disabled ? ' (vypnuté)' : ''));" +
      "return JSON.stringify({ znaků: i ? [...i.value].length : null, nfc: i ? i.value === i.value.normalize('NFC') : null, tlačítka: b, hláška: f.querySelector('.error-text')?.textContent ?? '' });",
  );
}

async function fill(name, text) {
  const input = await inModal(By.css(`input[name="${name}"]`));
  await input.clear();
  await input.sendKeys(text);
}

test("Nastavení hesla a otevření jen s heslem", async () => {
  await newTreeWithPerson();
  await openDialog();
  await el(containing("zatím heslem chráněný není"));

  // nová hesla se musí shodovat
  await fill("new", "rodinné tajemství");
  await fill("repeat", "rodinné tajemstv");
  await (await inModal(byText("Nastavit heslo", "button"))).click();
  await el(containing("Hesla se neshodují."));
  await fill("repeat", "rodinné tajemství");
  await (await inModal(byText("Nastavit heslo", "button"))).click();
  // program před nahrazením souboru počká na zálohu na pozadí (až 30 s), pak převádí i zálohy
  await gone(By.css("[aria-modal]"), 45000);

  // uložení (místo dialogu pro výběr souboru přímo příkazem programu)
  await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke('save_tree_as', { path: arguments[0] }).then(() => done(), (e) => done(e));",
    file,
  );
  assert.ok(existsSync(file));
  // soubor je zašifrovaný: bez hlavičky SQLite a bez čitelných jmen
  const bytes = readFileSync(file);
  assert.notEqual(bytes.subarray(0, 15).toString("latin1"), "SQLite format 3");
  assert.equal(bytes.includes(Buffer.from("Testovací")), false);

  // změna hesla vyžaduje současné heslo
  await openDialog();
  await el(containing("Rodokmen je chráněný heslem."));
  await fill("current", "špatně");
  await fill("new", "nové heslo");
  await fill("repeat", "nové heslo");
  await (await inModal(byText("Změnit heslo", "button"))).click();
  await el(containing("Současné heslo není správné."));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // otevření uloženého souboru (jako dvojklikem): program chce heslo; okno se
  // nejdřív načte znovu a začne úvodní obrazovkou
  // nový rodokmen je v naposledy otevřených; bez nich začne okno úvodní obrazovkou
  await driver.executeScript("localStorage.removeItem('recentFiles')");
  await driver.navigate().refresh();
  await el(byText("Nový rodokmen", "button"));
  const second = spawn(exe, [file], { stdio: "ignore" });
  await el(containing("Rodokmen je chráněný heslem.", "span"), 20000);
  const pw = await el(By.css('form.password input[type="password"]'));
  await pw.sendKeys("špatně");
  await click(byText("Otevřít", "button"));
  await el(containing("Heslo není správné."));
  await pw.clear();
  await pw.sendKeys("rodinné tajemství");
  const before = await formState();
  const started = Date.now();
  await click(byText("Otevřít", "button"));
  try {
    await el(containing("Jan Testovací", "h1"));
    console.log(`otevření se správným heslem: ${Date.now() - started} ms`);
  } catch (e) {
    // Při selhání vypsat, co se dělo: bylo tlačítko vypnuté (program ještě pracoval),
    // bylo v poli celé heslo, a otevře se rodokmen jen později?
    const after = await formState();
    let late = "neotevřel se ani za dalších 30 s";
    try {
      await el(containing("Jan Testovací", "h1"), 30000);
      late = `otevřel se až po ${Date.now() - started} ms`;
    } catch {
      // zůstává neotevřený
    }
    console.log("heslo: před kliknutím", before, "| po 10 s", after, "|", late);
    throw e;
  }
  second.kill();
  // Zašifrovaný soubor je teď naposledy otevřený rodokmen; po smazání ho další
  // testy při spuštění neotevírají (jinak by nad oknem zůstala výzva k heslu).
  // Ve Windows ho otevřený program drží zamčený; pak zůstane a nevadí to.
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch (e) {
    if (e.code !== "EBUSY" && e.code !== "EPERM") throw e;
  }
});
