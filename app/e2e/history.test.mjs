// Historie změn: vrácené úpravy nezmizí beze stopy a před návratem o víc kroků se stav odloží
// do záloh. Rozbalená úprava ukáže starou a novou hodnotu. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, containing, driver, el, gone, inModal, menu, modal, useApp } from "./helpers.mjs";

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

  await menu("Rodokmen", "Historie a zálohy…");
  await (await inModal(byText("Vrátit rodokmen do stavu při otevření", "button"))).click();
  await driver.wait(async () => (await invoke("history_list", {})).undone.length === 2, 10000);
  const aside = (await invoke("list_backups", { path: saved })).filter((b) => b.label === "před vrácením změn");
  assert.equal(aside.length, 1);

  // nová úprava zahodí možnost Znovu, stopa po vrácených zůstane
  assert.equal((await add("František")).error, undefined);
  await driver.navigate().refresh();
  await el(containing("František"));
  await menu("Rodokmen", "Historie a zálohy…");
  await inModal(byText("Historie a zálohy"));
  await inModal(containing("vráceno", "button"));
  const back = await driver.executeScript(
    "return [...document.querySelectorAll('[aria-modal] .label.back')].map((e) => e.textContent.trim())",
  );
  assert.deepEqual(back, ["Přidání osoby Emil Vzorek", "Přidání osoby Dalibor Vzorek"]);
});

test("rozbalená úprava ukáže, co se změnilo, a hledání najde osobu", async () => {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  const data = (date, id = null) => ({
    sex: "Female", living: false, locked: false, attributes: [], notes: [],
    names: [{ given: "Gita", surname: "Vzorek", prefix_title: "", suffix_title: "", kind: "Primary" }],
    events: [{ id, kind: "birth", date, place: "", description: "", details: [] }],
  });
  const added = await invoke("create_person", { data: data("1850") });
  assert.equal(added.error, undefined);
  const person = (await invoke("history_list", {})).done.at(-1).person;
  const card = await invoke("person_card", { id: person });
  const edited = await invoke("update_person", { id: person, data: data("12.3.1851", card.events[0].id) });
  assert.equal(edited.error, undefined);

  await menu("Rodokmen", "Historie a zálohy…");
  const field = await inModal(By.css("input[type=search]"));
  await field.sendKeys("gita");
  await driver.wait(async () => (await (await modal()).findElements(By.css(".row"))).length === 2, 10000);
  await (await inModal(containing("Úprava osoby Gita Vzorek", "button"))).click();
  const detail = await inModal(By.css(".detail dl"));
  assert.equal((await detail.getText()).replace(/\s+/g, " "), "Narození 1850 → 12.3.1851");

  // dřívější úpravy jde jen prohlížet
  await field.clear();
  await field.sendKeys("cyril");
  await (await inModal(containing("Přidání osoby Cyril Vzorek", "button"))).click();
  await inModal(byText("Ukázat kartu osoby", "button"));
  assert.equal((await (await modal()).findElements(byText("Vrátit rodokmen do stavu po této úpravě", "button"))).length, 0);
});

test("velká úprava řekne, že je uložená, a místo výpisu ukáže počet osob", async () => {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  const added = await invoke("create_person", {
    data: {
      sex: "Male", living: false, locked: false, attributes: [], notes: [],
      names: [{ given: "Hugo", surname: "Vzorek", prefix_title: "", suffix_title: "", kind: "Primary" }],
      events: Array.from({ length: 2100 }, (_, i) => ({ id: null, kind: "residence", date: String(1000 + (i % 900)), place: "", description: "", details: [] })),
    },
  });
  assert.equal(added.error, undefined);
  await menu("Rodokmen", "Historie a zálohy…");
  await (await inModal(containing("Přidání osoby Hugo Vzorek", "button"))).click();
  const text = await (await inModal(By.css(".detail"))).getText();
  assert.match(text, /Přibylo: 1 osoba/);
  assert.match(text, /Celá úprava je v rodokmenu uložená/);
});
