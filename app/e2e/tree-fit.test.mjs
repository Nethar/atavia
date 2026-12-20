// „Celý strom“ nechá kolem stromu stejný okraj jako posuvníky, takže se po něm posuvníky
// neukážou (dřív se ukázaly a na Windows se pak střídavě ukazovaly a mizely – strom blikal).
// Plocha stromu nikdy nepřesahuje okno. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-fit-"));
const ged = path.join(dir, "predci.ged");
const saved = path.join(dir, "Predci.atavia");

// čtyři generace předků Jana Předka (31 osob)
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
const ids = [];
(function collect(id, depth) {
  ids.push(id);
  if (depth) [id * 2, id * 2 + 1].forEach((c) => collect(c, depth - 1));
})(1, 4);
for (const id of ids) {
  lines.push(`0 @I${id}@ INDI`, `1 NAME ${id === 1 ? "Jan" : `Předek${id}`} /Předek/`, `1 SEX ${id % 2 && id > 1 ? "F" : "M"}`);
  lines.push("1 BIRT", `2 DATE ${1950 - Math.floor(Math.log2(id)) * 30}`);
}
for (const id of ids.filter((i) => i < 16)) lines.push(`0 @F${id}@ FAM`, `1 HUSB @I${id * 2}@`, `1 WIFE @I${id * 2 + 1}@`, `1 CHIL @I${id}@`);
lines.push("0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

after(async () => {
  await driver?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');").catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

test("po „Celý strom“ nejsou posuvníky a plocha nepřesahuje okno", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {} }), null);
  assert.equal(await invoke("save_tree_as", { path: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Předci' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("31 z 31 osob"), 20000);
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Jan')]"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await el(By.css(".canvas svg g.node"));
  for (const [w, h] of [[1280, 800], [1000, 640], [1500, 900]]) {
    await driver.manage().window().setRect({ width: w, height: h });
    await new Promise((r) => setTimeout(r, 300));
    const more = await driver.findElements(By.css("button.more.up"));
    if (more.length) await more[0].click();
    await click(byText("Celý strom", "button"));
    await new Promise((r) => setTimeout(r, 300));
    assert.equal((await driver.findElements(By.css(".canvas .track"))).length, 0, `posuvníky po Celý strom v okně ${w}×${h}`);
    // posuvníky po posunu jsou uvnitř plochy (nepřesahují okno)
    await driver.executeScript("document.querySelector('.canvas svg').dispatchEvent(new WheelEvent('wheel', { deltaX: 400, deltaY: 300, bubbles: true, cancelable: true }))");
    await el(By.css(".canvas .track"));
    const overflow = await driver.executeScript(
      "const c = document.querySelector('.canvas').getBoundingClientRect(); return [...document.querySelectorAll('.canvas .thumb')].some((t) => { const r = t.getBoundingClientRect(); return r.right > c.right + 0.5 || r.bottom > c.bottom + 0.5; })",
    );
    assert.equal(overflow, false);
  }
});
