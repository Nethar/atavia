// Upozornění, že je rodokmen otevřený na jiném počítači: značka „*.otevreno“ vedle souboru.
import { after, test } from "node:test";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, containing, driver, el, exe, gone, inModal, modal, useApp } from "./helpers.mjs";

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

/** Příkaz jádra programu přímo z testu. */
const call = (cmd, args = {}) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e)));",
    cmd,
    args,
  );
const waitFor = (check, what) => driver.wait(async () => check(), 10000, what);
const marker = (file) => `${file}.otevreno`;

/** Otevře soubor jako dvojklikem (druhé spuštění programu ho předá oknu). */
async function openFile(file) {
  const second = spawn(exe, [file], { stdio: "ignore" });
  await new Promise((r) => second.on("exit", r));
}

test("otevřený rodokmen má vedle sebe značku a před otevřením na druhém počítači se program zeptá", async () => {
  // rodokmen se založí přímo příkazem (bez formuláře první osoby)
  const file = path.join(mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-")), "Sdílený rodokmen.atavia");
  await call("new_tree", { path: file });
  // značka s názvem tohoto počítače
  await waitFor(() => existsSync(marker(file)), "značka nevznikla");
  const own = readFileSync(marker(file), "utf8");
  assert.match(own, /^computer=.+$/m);
  assert.match(own, /^time=\d+$/m);

  // rodokmen je mezitím otevřený na jiném počítači
  const foreign = () =>
    writeFileSync(marker(file), `computer=JINY-POCITAC\ntime=${Math.floor(Date.now() / 1000) - 3 * 60}\n`);
  await call("close_tree");
  // vlastní značka se zavřením smaže
  await waitFor(() => !existsSync(marker(file)), "značka po zavření zůstala");
  foreign();

  // Zrušit: rodokmen se neotevře
  await openFile(file);
  await modal();
  await el(containing("Rodokmen je otevřený na počítači JINY-POCITAC (naposledy před 3 minutami). Když budete pracovat na obou, jedny změny se ztratí."));
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
  // cizí značka zůstala
  assert.match(readFileSync(marker(file), "utf8"), /JINY-POCITAC/);

  // Přesto otevřít: rodokmen se otevře a značku převezme tento počítač
  await openFile(file);
  await modal();
  await (await inModal(byText("Přesto otevřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await waitFor(() => existsSync(marker(file)) && !readFileSync(marker(file), "utf8").includes("JINY-POCITAC"), "značka se nepřevzala");
});
