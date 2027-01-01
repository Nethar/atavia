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
  await call("new_tree", { path: other });
  await call("close_tree");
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

const renamed = path.join(dir, "Nový název.atavia");

test("zálohy přejmenovaného rodokmenu zůstanou u něj", async () => {
  await call("close_tree");
  renameSync(file, renamed);
  await driver.executeScript("localStorage.setItem('recentFiles', '[]')");
  await driver.navigate().refresh();
  await el(byText("Nový rodokmen", "button"));
  spawn(exe, [renamed], { stdio: "ignore" });
  await el(containing("Zálohový", "h1"), 20000);
  await driver.wait(async () => (await call("list_backups", { path: renamed })).length > 0, 10000);

  await menu("Soubor", "Obnovit ze zálohy…");
  await el(By.css('[aria-modal] [role=tab][aria-selected=true][data-tab=backups]'));
  await el(By.xpath("//*[@aria-modal]//li[contains(., 'tehdy „Rodina“')]"));
  const old = By.xpath("//*[@aria-modal]//select/option[starts-with(normalize-space(.), 'Rodina (')]");
  assert.equal((await driver.findElements(old)).length, 0, "zálohy nejsou pod dvěma názvy");
  // i s takovou zálohou jde dnešní stav porovnat
  await driver.wait(async () => !(await driver.findElement(By.css("[aria-modal]")).getText()).includes("porovnává se…"), 15000);
  assert.ok(!(await driver.findElement(By.css("[aria-modal]")).getText()).includes("nejde přečíst"));
  await click(By.xpath("//*[@aria-modal]//li[contains(., 'tehdy „Rodina“')]//button"));
  await (await inModal(By.css(".confirm button.primary"))).click();
  await gone(By.css("[aria-modal]"));
  await el(byText("Nový název", "button"), 20000);
  assert.ok(!existsSync(file), "obnoví se do přejmenovaného souboru");

  // záloha z doby před přejmenováním otevřená ze složky vede k dnešnímu souboru
  await openBackup((await backups())[0]);
  await (await inModal(byText("Otevřít místo toho současný rodokmen", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(byText("Nový název", "button"));
});

const other = path.join(dir, "Jiný.atavia");
const openBackup = async (backup) => {
  spawn(exe, [backup.path], { stdio: "ignore" });
  await el(containing("Otevíráte zálohu, ne svůj rodokmen", "strong"), 20000);
};
const recent = () => driver.executeScript("return localStorage.getItem('recentFiles')");

test("záloha otevřená ze složky záloh, původní rodokmen chybí: obnoví se jako nový soubor", async () => {
  const [backup] = await backups();
  await call("close_tree");
  rmSync(renamed);
  spawn(exe, [other], { stdio: "ignore" });
  await el(byText("Jiný", "button"), 20000);
  await openBackup(backup);
  await el(containing("Původní rodokmen program nenašel", "p"));
  await el(byText("Jiný", "button")); // dosavadní rodokmen zůstal otevřený
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await openBackup(backup);
  const back = path.join(dir, "Ze složky záloh.atavia");
  await driver.executeScript("window.__treeSave = arguments[0]", back);
  await (await inModal(byText("Obnovit zálohu…", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(byText("Ze složky záloh", "button"), 20000);
  assert.ok(existsSync(back) && existsSync(backup.path));
  assert.ok(!(await recent()).includes(path.basename(backup.path)));
});

test("záloha otevřená ze složky záloh: otevře se současný rodokmen, nebo se k záloze vrátí", async () => {
  const own = path.join(dir, "Ze složky záloh.atavia");
  const mine = () => call("list_backups", { path: own });
  const [backup] = await driver.wait(async () => { const b = await mine(); return b.length > 0 && b; }, 10000);
  await new Promise((r) => setTimeout(r, 1100)); // další záloha až v jiné sekundě, jinak by tuhle nahradila
  await call("create_person", { data: person("Emil") });
  // jiný otevřený rodokmen, aby bylo co vyměnit
  spawn(exe, [other], { stdio: "ignore" });
  await el(byText("Jiný", "button"), 20000);

  await openBackup(backup);
  await (await inModal(byText("Otevřít místo toho současný rodokmen", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(byText("Ze složky záloh", "button"), 20000);
  await el(containing("Emil", "li"));

  await openBackup(backup);
  await (await inModal(byText("Vrátit rodokmen k této záloze…", "button"))).click();
  await (await inModal(By.css(".confirm button.primary"))).click();
  await gone(By.css("[aria-modal]"));
  await gone(containing("Emil", "li"));
  assert.ok((await mine()).some((b) => b.before_restore), "současný stav se odložil mezi zálohy");
});
