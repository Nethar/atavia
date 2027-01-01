// První spuštění: uvítání začne výběrem jazyka, po potvrzení se už neptá.
import assert from "node:assert/strict";
import { test, after } from "node:test";
import { By, byText, click, containing, driver, el, gone, useApp } from "./helpers.mjs";

const KEYS = ["language", "welcome.shown", "recentFiles", "researchCountries"];
const run = (code, ...args) => driver.executeScript(code, ...args);
const saved = (key) => run("return localStorage.getItem(arguments[0])", key);

/** Spustí program s prázdným nastavením a zadanými jazyky počítače. */
async function start(keep = {}) {
  await run(
    "arguments[0].forEach((k) => localStorage.removeItem(k)); Object.entries(arguments[1]).forEach(([k, v]) => localStorage.setItem(k, v)); sessionStorage.setItem('e2eWelcome', '1');",
    KEYS,
    keep,
  );
  await driver.navigate().refresh();
}

after(async () => {
  await run("localStorage.clear(); sessionStorage.clear();").catch(() => {});
});

useApp();

const language = (name) => By.xpath(`//div[contains(@class,'languages')]//label[normalize-space(.)='${name}']`);

test("jazyk se vybere, potvrdí a příště se program neptá", async () => {
  await start();
  await el(By.css("[aria-modal] .languages"));
  // předvolený je jazyk počítače, v seznamu jsou všechny a nic se zatím neuložilo
  assert.equal((await driver.findElements(By.css(".languages label"))).length, 7);
  assert.equal((await driver.findElements(By.css(".languages label.on"))).length, 1);
  assert.equal(await saved("language"), null);

  // popisky se přepnou hned, uloží se až potvrzením
  await click(language("Deutsch"));
  await el(byText("Sprache wählen", "h2"));
  assert.equal(await saved("language"), null);
  await click(language("Čeština"));
  await el(byText("Vyberte jazyk programu", "h2"));
  if (process.env.SHOT) (await import("node:fs")).writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");
  await click(byText("Pokračovat", "button"));
  await el(containing("Děkuji, že jste si vybrali Atavii!", "p"));
  assert.equal(await saved("language"), "cs");
  await click(byText("Pustit se do toho", "button"));
  await gone(By.css("[aria-modal]"));

  await driver.navigate().refresh();
  await driver.sleep(1500);
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0);
});

test("okno zavřené křížkem si nechá vybraný jazyk", async () => {
  await start();
  await click(language("Polski"));
  await click(By.css("[aria-modal] button[aria-label='Zamknij']"));
  await gone(By.css("[aria-modal]"));
  assert.equal(await saved("language"), "pl");
});

test("kdo už s programem pracoval, toho se na jazyk neptá a zůstane česky", async () => {
  await start({ recentFiles: JSON.stringify([{ path: "/nikde/rodokmen.atavia", name: "Rodokmen" }]) });
  await el(containing("Děkuji, že jste si vybrali Atavii!", "p"));
  assert.equal((await driver.findElements(By.css(".languages"))).length, 0);
  await click(byText("Pustit se do toho", "button"));
  await gone(By.css("[aria-modal]"));
});
