// Zálohy rodokmenu: u každé je vidět, v čem se liší od dnešního stavu.
import { after, test } from "node:test";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, renameSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, exe, gone, inModal, menu, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-zalohy-"));
const file = path.join(dir, "Rodina.atavia");

const call = async (cmd, args = {}) => {
  const r = await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ value: v }), (e) => done({ error: String(e?.message ?? e) }));",
    cmd,
    args,
  );
  assert.equal(r.error, undefined, `${cmd}: ${r.error}`);
  return r.value;
};
const person = (given) => ({
  sex: "Male",
  living: true,
  locked: false,
  names: [{ given, surname: "Zálohový", kind: "Primary", prefix_title: "", suffix_title: "" }],
  events: [],
  attributes: [],
  notes: [],
});
const backups = () => call("list_backups", { path: file });
const diffs = async () => {
  await menu("Rodokmen", "Historie a zálohy…");
  await (await inModal(byText("Zálohy", "button"))).click();
  return driver.wait(async () => {
    const texts = await driver.executeScript(
      "return [...document.querySelectorAll('[aria-modal] .diff')].map((e) => e.textContent.trim())",
    );
    return texts.length > 0 && texts.every((t) => t !== "porovnává se…") && texts;
  }, 15000);
};

useApp();

after(async () => {
  await driver?.executeScript("localStorage.removeItem('recentFiles'); delete window.__treeSave;").catch(() => {});
  await call("close_tree").catch(() => {});
  rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
});

test("u zálohy je napsané, kolik osob v ní chybí a kolik je jiných", async () => {
  await call("new_tree", { path: file });
  for (const given of ["Adam", "Bedřich"]) await call("create_person", { data: person(given) });
  await call("close_tree");
  // zálohy ze zakládání pryč; záloha má v názvu čas na sekundy, další proto až v jiné sekundě
  await driver.wait(async () => (await backups()).length > 0, 10000);
  await new Promise((r) => setTimeout(r, 1100));
  const old = await backups();
  spawn(exe, [file], { stdio: "ignore" });
  await el(containing("Zálohový", "h1"), 20000);
  await driver.wait(async () => (await backups()).length > old.length, 10000);
  for (const b of old) rmSync(b.path, { force: true });
  assert.deepEqual(await diffs(), ["stejné jako teď"]);
  await (await inModal(byText("Zavřít", "button"))).click();

  await call("create_person", { data: person("Cyril") });
  await call("create_person", { data: person("David") });
  await call("update_person", { id: 1, data: person("Adam Jan") });
  // poškozená záloha se pozná a ostatním nevadí
  const [good] = await backups();
  writeFileSync(good.path.replace(/\d{4}-\d\d-\d\d /, "2020-01-01 "), "nic");
  assert.deepEqual(await diffs(), ["o 2 osoby méně, 1 osoba upravená", "nejde přečíst"]);
});

const missing = containing("Soubor Rodina.atavia na svém místě není", "strong");

test("smazaný rodokmen program po spuštění ohlásí a vrátí ze zálohy", async () => {
  await (await inModal(byText("Zavřít", "button"))).click();
  await call("close_tree");
  // ve složce nesmí zůstat poškozená záloha z předchozího testu jako nejnovější
  const now = await driver.wait(async () => { const b = await backups(); return b.length > 1 && b; }, 10000);
  rmSync(now.at(-1).path);
  rmSync(file);
  await driver.navigate().refresh();
  await el(missing);
  await el(byText("Rodina", "strong"));
  assert.ok(!existsSync(file), "chybějící soubor se nesmí založit prázdný");
  await click(By.css(".missing button.primary"));
  await el(By.css('[aria-modal][aria-label="Obnovení ze zálohy"]'));
  assert.equal((await driver.findElements(By.css("[role=tab]"))).length, 0, "bez rodokmenu nejsou záložky");
  await (await inModal(byText("Obnovit", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Zálohový", "h1"), 20000);
  assert.ok(existsSync(file));
  assert.equal((await driver.findElements(missing)).length, 0);
});

test("zálohy přejmenovaného rodokmenu jdou najít pod původním názvem", async () => {
  await call("close_tree");
  const renamed = path.join(dir, "Nový název.atavia");
  renameSync(file, renamed);
  await driver.executeScript("localStorage.setItem('recentFiles', '[]')");
  await driver.navigate().refresh();
  await el(byText("Nový rodokmen", "button"));
  spawn(exe, [renamed], { stdio: "ignore" });
  await el(containing("Zálohový", "h1"), 20000);
  await driver.wait(async () => (await call("list_backups", { path: renamed })).length > 0, 10000);

  await menu("Soubor", "Obnovit ze zálohy…");
  await el(By.css('[aria-modal] [role=tab][aria-selected=true][data-tab=backups]'));
  await click(By.xpath("//*[@aria-modal]//select/option[starts-with(normalize-space(.), 'Rodina (')]"));
  const copy = path.join(dir, "Obnovený.atavia");
  await driver.executeScript("window.__treeSave = arguments[0]", copy);
  await (await inModal(byText("Obnovit", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(byText("Obnovený", "button"), 20000);
  assert.ok(existsSync(copy) && existsSync(renamed) && !existsSync(file));
});

test("soubor otevřený přímo ze složky záloh nabídne obnovu", async () => {
  const [backup] = await backups();
  const back = path.join(dir, "Ze složky záloh.atavia");
  await driver.executeScript("window.__treeSave = arguments[0]", back);
  spawn(exe, [backup.path], { stdio: "ignore" });
  await el(containing("Otevíraný soubor je záloha z", "p"), 20000);
  await el(byText("Obnovený", "button")); // dosavadní rodokmen zůstal otevřený
  await (await inModal(byText("Obnovit tuto zálohu", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(byText("Ze složky záloh", "button"), 20000);
  assert.ok(existsSync(back) && existsSync(backup.path));
  const recent = await driver.executeScript("return localStorage.getItem('recentFiles')");
  assert.ok(!recent.includes(path.basename(backup.path)), recent);
});
