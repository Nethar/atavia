// Spuštění programu souborem (dvojklik na rodokmen, když program neběží): otevře se tento
// soubor a zůstane otevřený, i když byl naposledy otevřený jiný rodokmen.
// Spuštění napodobí znovu načtené okno se souborem čekajícím v jádru: ovladač na Windows
// neumí programu předat soubor na příkazové řádce (čtení příkazové řádky má test v system.rs).
// Syntetická data.
import { after, test } from "node:test";
import { spawn } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, containing, driver, el, exe, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-"));

/** Malý rodokmen s jednou osobou ve formátu Ancestry 1 (.rodx = XML). */
function rodx(name, surname) {
  const file = path.join(dir, `${name}.rodx`);
  writeFileSync(
    file,
    `<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><Version><MajorVersion>1</MajorVersion><MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>
<General><Name>${name}</Name><ActivePerson>1</ActivePerson></General><Photos/><Documents/><Files/><Groups/>
<People><Person><Number>1</Number><ID>1</ID><FirstName>Bohumil</FirstName><LastName>${surname}</LastName><Gender>M</Gender>
<Locked>false</Locked><IsLiving>false</IsLiving><Head>false</Head><InsertDate/><LastChange/></Person></People>
<Partnerships/><Trees/></Ancestry>`,
  );
  return file;
}

const recentPath = () => driver.executeScript("return JSON.parse(localStorage.getItem('recentFiles') || '[]')[0]?.path");
/** Okno se načte znovu jako po spuštění programu; `file` = soubor, kterým se program spustil. */
async function startWith(file) {
  if (file)
    await driver.executeAsyncScript(
      "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('test_pending_file', { path: arguments[0] }).then(() => done(), () => done());",
      file,
    );
  await driver.navigate().refresh();
}

// zápis localStorage se do souboru dostane se zpožděním
const settle = () => new Promise((r) => setTimeout(r, 2500));

/** Otevře soubor druhým spuštěním programu a vrátí cestu k převedenému rodokmenu (.atavia). */
async function openRunning(file, surname) {
  spawn(exe, [file], { stdio: "ignore" });
  await el(containing(`Bohumil ${surname}`, "h1"), 20000);
  const saved = await recentPath();
  assert.ok(saved?.endsWith(".atavia"), saved);
  return saved;
}

after(async () => {
  await driver?.executeScript("localStorage.removeItem('recentFiles');").catch(() => {});
  await settle();
});

useApp();

test("soubor předaný při spuštění zůstane otevřený místo naposledy otevřeného", async () => {
  const chosen = await openRunning(rodx("Vybraný rodokmen", "Vybraný"), "Vybraný");
  const last = await openRunning(rodx("Poslední rodokmen", "Poslední"), "Poslední");
  assert.notEqual(chosen, last);

  await startWith(chosen);
  await el(containing("Bohumil Vybraný", "h1"), 20000);
  // čas na případné přeskočení na naposledy otevřený
  await new Promise((r) => setTimeout(r, 2000));
  assert.equal(await (await el(By.css("h1"))).getText(), "Bohumil Vybraný");
  assert.equal(await recentPath(), chosen);
});

test("bez souboru se po spuštění otevře naposledy otevřený rodokmen", async () => {
  await startWith();
  await el(containing("Bohumil Vybraný", "h1"), 20000);
});
