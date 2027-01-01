// Zámek rodokmenu (Rodokmen › Údaje o rodokmenu › Zamknout rodokmen): zamčený jde jen
// prohlížet, odemčení platí do zavření, heslo je nepovinné a zapomenuté řeší kopie bez zámku.
import { after, test } from "node:test";
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, exe, gone, inModal, menu, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-zamek-"));
const file = path.join(dir, "Zamčená rodina.atavia");

const call = (cmd, args = {}) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ value: v }), (e) => done({ error: String(e?.message ?? e) }));",
    cmd,
    args,
  );
const person = (given) => ({
  sex: "Male",
  living: true,
  locked: false,
  names: [{ given, surname: "Zamčený", kind: "Primary", prefix_title: "", suffix_title: "" }],
  events: [],
  attributes: [],
  notes: [],
});
const given = By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']");
const bar = containing("Rodokmen je zamčený, jde jen prohlížet", "span");
const toggle = By.css(".lock-toggle input[type=checkbox]");
const people = async () => (await driver.findElements(By.css("ul.people button[data-id]"))).length;
const givenEnabled = async (want) =>
  driver.wait(async () => (await (await el(given)).isEnabled()) === want, 10000, `políčko Jméno: čeká se ${want}`);
const fill = async (name, text) => {
  const input = await inModal(By.css(`input[name="${name}"]`));
  await input.clear();
  await input.sendKeys(text);
};
const press = async (text) => (await inModal(byText(text, "button"))).click();
const noWindow = () => gone(By.css("[aria-modal]"));
/** Zamčení i odemčení nechá okno Údaje o rodokmenu otevřené, karta je pod ním. */
const closeInfo = async () => {
  await press("Zavřít");
  await noWindow();
};
const lockWindowGone = () => driver.wait(async () => (await driver.findElements(By.css("[aria-modal]"))).length === 1, 10000);
const info = async () => {
  await menu("Rodokmen", "Údaje o rodokmenu");
  await el(toggle);
};
const card = async () => {
  await click(By.css("ul.people button[data-id]"));
  await el(given);
};
const checked = async () => (await el(toggle)).isSelected();
async function open(tree) {
  await menu("Soubor", "Zavřít");
  await el(byText("Nový rodokmen", "button"));
  spawn(exe, [tree], { stdio: "ignore" });
  await el(containing("Jan Zamčený", "h1"), 20000);
}

after(async () => {
  await driver?.executeScript("localStorage.removeItem('recentFiles'); localStorage.removeItem('openLastOnStart'); delete window.__treeSave;").catch(() => {});
  if (driver) await call("close_tree").catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
});

useApp({ inlineCard: true });

test("zamčení bez hesla: jen prohlížení, odemčení do zavření, vypnutí natrvalo", async () => {
  assert.equal((await call("new_tree", { path: file })).error, undefined);
  assert.equal((await call("create_person", { data: person("Jan") })).error, undefined);
  await call("close_tree");
  spawn(exe, [file], { stdio: "ignore" });
  await el(containing("Jan Zamčený", "h1"), 20000);
  await givenEnabled(true);

  await info();
  assert.equal(await checked(), false);
  await click(toggle);
  await el(containing("Soubor nešifruje"));
  await press("Zrušit");
  await lockWindowGone();
  assert.equal(await checked(), false);
  await click(toggle);
  await press("Zamknout");
  await lockWindowGone();
  await el(bar);
  assert.equal(await checked(), true);
  await closeInfo();

  // na kartě nejde psát a pokus o úpravu vysvětlí, co dělat
  await card();
  await givenEnabled(false);
  await click(By.css(".split button:first-child"));
  await el(containing("Chcete-li ho upravovat, nahoře ho odemkněte", "div"));
  assert.equal(await people(), 1);
  assert.match((await call("create_person", { data: person("Petr") })).error, /zamčený/);

  // po otevření je pořád zamčený a prohlížení soubor nezmění
  await open(file);
  const before = readFileSync(file);
  await el(bar);
  await givenEnabled(false);
  await open(file);
  assert.ok(readFileSync(file).equals(before), "soubor se změnil");

  await click(byText("Odemknout", "button"));
  await gone(bar);
  await givenEnabled(true);
  assert.equal((await call("create_person", { data: person("Petr") })).error, undefined);
  await info();
  assert.equal(await checked(), true);
  await click(byText("Zamknout hned", "button"));
  await el(bar);
  await closeInfo();
  await click(byText("Odemknout", "button"));
  await gone(bar);

  await open(file);
  await el(bar);
  await info();
  await click(toggle);
  await gone(bar);
  await driver.wait(async () => !(await checked()), 10000, "zámek zůstal zapnutý");
  await closeInfo();
  await open(file);
  await givenEnabled(true);
  assert.equal((await driver.findElements(bar)).length, 0);
});

test("zamčení s heslem a kopie bez zámku při zapomenutém hesle", async () => {
  await info();
  await click(toggle);
  await fill("lock-new", "tajné");
  await fill("lock-repeat", "jiné");
  await press("Zamknout");
  await el(containing("Hesla se neshodují."));
  await fill("lock-repeat", "tajné");
  await press("Zamknout");
  await lockWindowGone();
  await el(bar);
  await el(containing("Odemyká se heslem."));

  // vypnout zámek ani odemknout bez hesla nejde
  await click(toggle);
  await press("Vypnout zámek");
  await el(containing("Heslo není správné."));
  await press("Zrušit");
  await lockWindowGone();
  assert.equal(await checked(), true);
  await closeInfo();
  await click(byText("Odemknout", "button"));
  await fill("lock-password", "jiné");
  await press("Odemknout");
  await el(containing("Heslo není správné."));
  await fill("lock-password", "tajné");
  await press("Odemknout");
  await noWindow();
  await gone(bar);
  await card();
  await givenEnabled(true);

  // zapomenuté heslo: kopie bez zámku, původní soubor zůstane zamčený
  await open(file);
  await el(bar);
  const copy = path.join(dir, "Kopie.atavia");
  await driver.executeScript(`window.__treeSave = ${JSON.stringify(copy)}`);
  await click(byText("Odemknout", "button"));
  await (await inModal(By.css("summary"))).click();
  await press("Uložit kopii bez zámku…");
  await gone(bar);
  await givenEnabled(true);
  await open(file);
  await el(bar);
});
