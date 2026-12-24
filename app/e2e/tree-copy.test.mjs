// Soubor › Uložit kopii…: celý rodokmen se uloží do dalšího souboru i s rozepsanou úpravou
// a dál zůstává otevřený původní. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, containing, driver, el, menu, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-kopie-"));
const file = path.join(dir, "Rodina.atavia");
const copy = path.join(dir, "Rodina kopie.atavia");

const call = (cmd, args = {}) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ value: v }), (e) => done({ error: String(e?.message ?? e) }));",
    cmd,
    args,
  );
const person = {
  sex: "Male",
  living: true,
  locked: false,
  names: [{ given: "Jan", surname: "Kopírovaný", kind: "Primary", prefix_title: "", suffix_title: "" }],
  events: [],
  attributes: [],
  notes: [],
};
const given = By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']");
const saveTo = (target) => driver.executeScript("window.__treeSave = arguments[0]", target);
/** Otevře soubor po novém načtení okna (jako naposledy otevřený). */
async function reopen(target) {
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Rodina' }])); localStorage.setItem('openLastOnStart', 'true');",
    target,
  );
  await driver.navigate().refresh();
}

after(async () => {
  await driver
    ?.executeScript("for (const k of ['recentFiles', 'openLastOnStart', 'tree-copy']) localStorage.removeItem(k); delete window.__treeSave;")
    .catch(() => {});
  await call("close_tree").catch(() => {});
  rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
});

useApp({ inlineCard: true });

test("kopie se uloží s rozepsanou úpravou a pracuje se dál v původním souboru", async () => {
  assert.equal((await call("new_tree", { path: file })).error, undefined);
  assert.equal((await call("create_person", { data: person })).error, undefined);
  await reopen(file);
  await el(containing("Jan Kopírovaný", "h1"));

  // rozepsané jméno (políčko pořád drží kurzor) je v kopii taky
  await saveTo(copy);
  const input = await el(given);
  await input.clear();
  await input.sendKeys("Matěj");
  await menu("Soubor", "Uložit kopii…");
  await el(containing("Kopie uložena: Rodina kopie.atavia"), 20000);
  const saved = readFileSync(copy);

  // další úprava jde jen do původního souboru
  assert.equal((await call("create_person", { data: person })).error, undefined);
  assert.ok(readFileSync(copy).equals(saved), "kopie se po uložení změnila");
  assert.deepEqual(readdirSync(dir).filter((n) => n.endsWith(".tmp")), []);
  // v naposledy otevřených zůstává původní soubor
  assert.ok(!(await driver.executeScript("return localStorage.getItem('recentFiles')")).includes(path.basename(copy)));

  // příště se nabídne stejná složka a název s datem; obsazený název dostane číslo
  const folder = await driver.executeScript("return JSON.parse(localStorage.getItem('tree-copy'))");
  assert.equal(path.resolve(folder), path.resolve(dir));
  const suggest = async (args) => (await call("suggest_copy_path", args)).value;
  assert.equal(
    path.basename(await suggest({ dir: folder, name: "Rod A/B", date: "2026-12-24" })),
    "Rod A B 2026-12-24.atavia",
  );
  assert.equal(path.basename(await suggest({ dir: folder, name: "Rodina", date: "kopie" })), "Rodina kopie (2).atavia");
  const gone = await suggest({ dir: path.join(dir, "odpojený disk"), name: "Rodina", date: "2026-12-24" });
  assert.ok(!gone.includes("odpojený disk"), gone);

  // právě otevřený soubor přepsat nejde
  await saveTo(file);
  await menu("Soubor", "Uložit kopii…");
  await el(containing("nelze uložit do souboru, který je právě otevřený"));

  // kopie se otevře a je v ní jen to, co v rodokmenu bylo při ukládání
  await reopen(copy);
  await el(containing("Matěj Kopírovaný", "h1"));
  assert.equal((await driver.findElements(By.css("ul.people button[data-id]"))).length, 1);
});
