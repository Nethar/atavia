// Soubor › Uložit zmenšenou kopii…: uloží další soubor, otevřený se nemění a kopie po otevření
// ukáže pruh. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, containing, driver, el, menu, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-zmensena-"));
const file = path.join(dir, "Rodina.atavia");
const copy = path.join(dir, "Rodina zmenšená.atavia");
const letter = path.join(dir, "dopis.pdf");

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
  names: [{ given: "Jan", surname: "Zmenšený", kind: "Primary", prefix_title: "", suffix_title: "" }],
  events: [],
  attributes: [],
  notes: [],
};
async function reopen(target) {
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Rodina' }])); localStorage.setItem('openLastOnStart', 'true');",
    target,
  );
  await driver.navigate().refresh();
  await el(containing("Jan Zmenšený", "h1"));
  await settled();
}

after(async () => {
  await driver
    ?.executeScript("for (const k of ['recentFiles', 'openLastOnStart', 'tree-copy', 'small-copy-hidden']) localStorage.removeItem(k); delete window.__treeSave;")
    .catch(() => {});
  await call("close_tree").catch(() => {});
  rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
});

useApp({ inlineCard: true });

test("zmenšená kopie bez dokumentů a pruh po jejím otevření", async () => {
  writeFileSync(letter, Buffer.alloc(3_000_000, 1));
  assert.equal((await call("new_tree", { path: file })).error, undefined);
  assert.equal((await call("create_person", { data: person })).error, undefined);
  const files = [{ path: letter, kind: "file", title: "Dopis", year: "", comment: "", link: false }];
  const added = await call("media_add", { person: null, files });
  assert.equal(added.error, undefined);
  await reopen(file);

  await driver.executeScript("window.__treeSave = arguments[0]", copy);
  await menu("Soubor", "Uložit zmenšenou kopii…");
  const total = By.css("[data-testid='small-copy-total']");
  const before = await (await el(total)).getText();
  await (await el(By.xpath("//label[contains(., 'Dokumenty, videa')]/input"))).click();
  await driver.wait(async () => (await (await el(total)).getText()) !== before, 5000);
  await (await el(By.xpath("//button[normalize-space()='Uložit kopii…']"))).click();
  await el(containing("Zmenšená kopie uložena: Rodina zmenšená.atavia"), 20000);
  assert.ok(readFileSync(copy).length < 1_500_000);
  assert.ok(readFileSync(file).length > 3_000_000);
  await (await el(By.xpath("//div[@role='dialog']//button[normalize-space()='Zavřít']"))).click();

  // kopie se ohlásí a pruh jde natrvalo skrýt
  await reopen(copy);
  const bar = By.css(".small-copy-bar");
  await el(bar);
  await (await el(By.css(".small-copy-bar button"))).click();
  await reopen(copy);
  await new Promise((r) => setTimeout(r, 500));
  assert.equal((await driver.findElements(bar)).length, 0);
});
