// Zavírání, když soubor rodokmenu zrovna drží jiný program: poslední změna se potichu neztratí,
// program řekne, co uložené není a proč, a nabídne zkusit to znovu. Soubor zamyká druhé spojení
// přímo v testu. Poslední test program ukončí, proto je v samostatném souboru. Syntetická data.
import { test } from "node:test";
import { spawnSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import { assert, By, byText, click, containing, driver, el, gone, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const running = () => spawnSync("pgrep", ["-x", "atavia"]).status === 0;
const failed = By.css('[data-closing="failed"]');
const button = (text) => By.xpath(`//*[@data-closing="failed"]//button[normalize-space(.)="${text}"]`);

/** Cesta k rodokmenu otevřenému v okně. */
const treeFile = () => driver.executeScript("return JSON.parse(localStorage.getItem('recentFiles') || '[]')[0]?.path");

/** Čte soubor, dokud se nezavolá vrácená funkce; do té doby do něj nejde zapsat. */
function hold(file) {
  const db = new DatabaseSync(file);
  db.exec("BEGIN; SELECT count(*) FROM meta");
  return () => {
    db.exec("COMMIT");
    db.close();
  };
}

function givenNames(file) {
  const db = new DatabaseSync(file, { readOnly: true });
  const names = db.prepare("SELECT given FROM person_name").all().map((r) => r.given);
  db.close();
  return names;
}

async function type(name) {
  const given = await el(By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']"));
  await given.clear();
  await given.sendKeys(name);
}

test("zavření rodokmenu se zeptá a bez uložení pokračuje jen na pokyn", async () => {
  await newTreeWithPerson();
  const file = await treeFile();
  await type("Neuložený");
  const release = hold(file);
  try {
    await menu("Soubor", "Zavřít");
    const box = await el(failed, 20000);
    const text = await box.getText();
    assert.match(text, /Jméno: Jan → Neuložený/);
    assert.match(text, /zaneprázdněný/);
    await click(button("Pokračovat bez uložení"));
    await gone(failed);
    await el(byText("Nový rodokmen", "button"), 20000);
  } finally {
    release();
  }
  assert.deepEqual(givenNames(file), ["Jan"]);
});

test("zavření programu: Zkusit znovu uloží změnu a program skončí", { skip: process.platform === "win32" }, async () => {
  await newTreeWithPerson();
  const file = await treeFile();
  await type("Zachráněný");
  await driver.executeScript("localStorage.removeItem('recentFiles')");
  const release = hold(file);
  let held = true;
  try {
    driver.executeScript("window.__TAURI_INTERNALS__.invoke('plugin:window|close', { label: 'main' })").catch(() => {});
    await el(failed, 20000);
    // soubor je pořád zamčený: okno zůstane a zeptá se znovu
    const first = await (await el(containing("Naposledy zkoušeno", "p"))).getText();
    await click(button("Zkusit znovu"));
    await driver.wait(async () => (await (await el(containing("Naposledy zkoušeno", "p"))).getText()) !== first, 20000);
    // program na odpověď čeká, i když lhůta pro zavření už dávno uplynula
    await new Promise((r) => setTimeout(r, 6000));
    assert.ok(running(), "program čeká na odpověď");
    release();
    held = false;
    await click(button("Zkusit znovu")).catch(() => {});
    for (let i = 0; i < 100 && running(); i++) await new Promise((r) => setTimeout(r, 100));
    assert.ok(!running(), "program po uložení skončil");
  } finally {
    if (held) release();
  }
  assert.deepEqual(givenNames(file), ["Zachráněný"]);
});
