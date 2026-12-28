// „Celý strom“ nechá kolem stromu stejný okraj jako posuvníky, takže se po něm posuvníky
// neukážou (dřív se ukázaly a na Windows se pak střídavě ukazovaly a mizely – strom blikal).
// Po otevření je celý strom vidět rovnou. Plocha stromu nikdy nepřesahuje okno. Data jsou syntetická.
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
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Předci' }]));" +
      // druh stromu z předchozího souboru testů (u potomků by tu Jan byl sám)
      "localStorage.setItem('openLastOnStart', 'true'); localStorage.removeItem('treeLook');" +
      // otevřený panel Nastavení stromu zúží plochu tak, že se strom ukáže jen zčásti
      "localStorage.removeItem('treeSettingsOpen');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("31 z 31 osob"), 20000);
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Jan')]"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await el(By.css(".canvas svg g.node"));
  // po otevření je vidět celý strom, i po změně druhu
  const allInside = () =>
    driver.executeScript(
      "const c = document.querySelector('.canvas').getBoundingClientRect(); const n = [...document.querySelectorAll('.canvas svg g.node rect.box')]; return n.length > 1 && n.every((e) => { const r = e.getBoundingClientRect(); return r.left >= c.left && r.right <= c.right && r.top >= c.top && r.bottom <= c.bottom; })",
    );
  await driver.wait(allInside, 5000, "po otevření není vidět celý strom");
  await click(By.css("button[data-mode='descendants']"));
  await click(By.css("button[data-mode='relatives']"));
  await driver.wait(allInside, 5000, "po změně druhu není vidět celý strom");
  // pohled, který si uživatel změní, zůstane
  const pan = "const s = document.querySelector('.canvas svg'); s.dispatchEvent(new WheelEvent('wheel', { deltaY: 120, bubbles: true, cancelable: true }))";
  const at = () => driver.executeScript("return document.querySelector('.canvas svg > g').getAttribute('transform')");
  await driver.executeScript(pan);
  await driver.sleep(100);
  const moved = await at();
  await driver.sleep(1800);
  assert.equal(await at(), moved, "pohled přeskočil sám");
  // se Shiftem kolečko posouvá jen do stran: nahoru doleva (obsah jde doprava)
  const place = async () => (await at()).match(/-?[\d.]+(?:e-?\d+)?/g).map(Number);
  const before = await place();
  await driver.executeScript(
    "document.querySelector('.canvas svg').dispatchEvent(new WheelEvent('wheel', { deltaY: -120, shiftKey: true, bubbles: true, cancelable: true }))",
  );
  await driver.sleep(100);
  const after = await place();
  assert.ok(Math.abs(after[0] - before[0] - 120) < 0.01, `posun do stran: ${before} → ${after}`);
  assert.deepEqual(after.slice(1), before.slice(1), "Shift s kolečkem nemá posouvat svisle ani měnit zvětšení");
  for (const [w, h] of [[1280, 800], [1000, 640], [1500, 900]]) {
    await driver.manage().window().setRect({ width: w, height: h });
    await new Promise((r) => setTimeout(r, 300));
    const more = await driver.findElements(By.css(".more.up button"));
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
