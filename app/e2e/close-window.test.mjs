// Zavření okna, když je kurzor ještě v políčku na kartě: rozepsané se před koncem programu
// uloží do souboru. Test program ukončí, proto je v samostatném souboru. Syntetická data.
// Na Windows se přeskočí (čeká na konec procesu přes pgrep).
import { test } from "node:test";
import { spawnSync } from "node:child_process";
import { DatabaseSync } from "node:sqlite";
import { assert, By, driver, el, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const running = () => spawnSync("pgrep", ["-x", "atavia"]).status === 0;

test("zavření okna nejdřív uloží rozepsané políčko", { skip: process.platform === "win32" }, async () => {
  await newTreeWithPerson();
  const file = await driver.executeScript("return JSON.parse(localStorage.getItem('recentFiles') || '[]')[0]?.path");
  assert.ok(file, "nový rodokmen je mezi naposledy otevřenými");
  const given = await el(By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']"));
  await given.clear();
  await given.sendKeys("Zavřený");
  // další soubor testů má začít úvodní obrazovkou
  await driver.executeScript("localStorage.removeItem('recentFiles')");

  // jako křížek okna nebo ⌘Q
  await driver.executeScript("window.__TAURI_INTERNALS__.invoke('plugin:window|close', { label: 'main' })").catch(() => {});
  for (let i = 0; i < 100 && running(); i++) await new Promise((r) => setTimeout(r, 100));
  assert.ok(!running(), "program po zavření okna skončil");

  const db = new DatabaseSync(file, { readOnly: true });
  const names = db.prepare("SELECT given FROM person_name").all().map((r) => r.given);
  db.close();
  assert.ok(names.includes("Zavřený"), `jména v souboru: ${names.join(", ")}`);
});
