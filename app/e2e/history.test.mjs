// Historie změn: vrácené úpravy nezmizí beze stopy a před návratem o víc kroků se stav odloží
// do záloh. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, containing, driver, el, inModal, menu, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-history-"));
const saved = path.join(dir, "historie.atavia");

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done(v ?? null), (e) => done({ error: String(e?.message ?? e) }));",
    cmd,
    args,
  );
const add = (given) =>
  invoke("create_person", {
    data: { sex: "Male", living: false, locked: false, names: [{ given, surname: "Vzorek", prefix_title: "", suffix_title: "", kind: "Primary" }], events: [], attributes: [], notes: [] },
  });

after(async () => {
  await driver
    ?.executeScript("for (const k of ['openLastOnStart', 'recentFiles']) localStorage.removeItem(k);")
    .catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

test("vrácené úpravy zůstanou v historii přeškrtnuté a stav před návratem je v zálohách", async () => {
  assert.equal((await invoke("new_tree", { path: saved })).error, undefined);
  for (const given of ["Adam", "Bedřich", "Cyril"]) assert.equal((await add(given)).error, undefined);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Historie' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  // kroky od otevření drží jádro; okno se jen znovu načte, rodokmen se tím otevře znovu
  await driver.navigate().refresh();
  await el(containing("Cyril"));
  for (const given of ["Dalibor", "Emil"]) assert.equal((await add(given)).error, undefined);

  await menu("Rodokmen", "Historie změn…");
  await (await inModal(containing("Stav při otevření", "button"))).click();
  await driver.wait(async () => (await invoke("history_list", {})).undone.length === 2, 10000);
  const aside = (await invoke("list_backups", { path: saved })).filter((b) => b.label === "před vrácením změn");
  assert.equal(aside.length, 1);

  // nová úprava zahodí možnost Znovu, stopa po vrácených zůstane
  assert.equal((await add("František")).error, undefined);
  await driver.navigate().refresh();
  await el(containing("František"));
  await menu("Rodokmen", "Historie změn…");
  await inModal(byText("Historie změn"));
  await inModal(containing("vráceno", "button"));
  const back = await driver.executeScript(
    "return [...document.querySelectorAll('[aria-modal] .label.back')].map((e) => e.textContent.trim())",
  );
  assert.deepEqual(back, ["Přidání osoby Emil Vzorek", "Přidání osoby Dalibor Vzorek"]);
});
