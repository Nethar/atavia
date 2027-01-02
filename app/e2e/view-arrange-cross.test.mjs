// Moje stromy: Znovu rozmístit u rodů, které se ženily křížem mezi sebou. Partneři se nesmějí
// roztahovat do nekonečna (strom o 40 osobách býval široký přes 400 000 bodů). Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, driver, el, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-cross-"));
const ged = path.join(dir, "rody.ged");
const saved = path.join(dir, "Rody.atavia");

// Čtyři rody po čtyřech generacích: syn každého rodu si bere dceru sousedního.
const KINS = 4;
const people = [];
const families = [];
const person = (sex) => people.push(sex);
let previous = null;
for (let g = 0; g < 4; g++) {
  const now = [];
  for (let i = 0; i < KINS; i++) {
    const [h, w] = previous ? [previous[i][0], previous[(i + 1) % KINS][1]] : [person("M"), person("F")];
    const kids = [person("M"), person("F")];
    families.push([h, w, kids]);
    now.push(kids);
  }
  previous = now;
}
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
people.forEach((sex, i) => {
  lines.push(`0 @I${i + 1}@ INDI`, `1 NAME Osoba${i + 1} /Smyšlený/`, `1 SEX ${sex}`);
  families.forEach(([h, w, kids], f) => {
    if (h === i + 1 || w === i + 1) lines.push(`1 FAMS @F${f + 1}@`);
    if (kids.includes(i + 1)) lines.push(`1 FAMC @F${f + 1}@`);
  });
});
families.forEach(([h, w, kids], f) => lines.push(`0 @F${f + 1}@ FAM`, `1 HUSB @I${h}@`, `1 WIFE @I${w}@`, ...kids.map((k) => `1 CHIL @I${k}@`)));
lines.push("0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

after(async () => {
  await driver?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');").catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

/** Boxy na ploše: [vlevo, nahoře, šířka]. */
const boxes = () =>
  driver.executeScript(`
    return [...document.querySelectorAll(".views svg g.node")].map((g) => {
      const m = g.transform.baseVal.consolidate().matrix;
      return [m.e, m.f, Number(g.querySelector("rect.box").getAttribute("width"))];
    });
  `);

test("Znovu rozmístit: křížové sňatky strom neroztáhnou", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  const data = { version: 1, comments: [], options: { lines: "square" }, boxes: people.map((_, i) => ({ key: `b${i}`, person: i + 1, x: i * 200, y: 0 })) };
  assert.equal(await invoke("save_view", { id: null, name: "Rody", data }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Rody' }]));" + "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(By.css("[data-view=tree]"));
  await click(By.css("button.my-trees"));
  await click(By.xpath('//button[@role="menuitem"][contains(., "Rody (")]'));
  await el(By.css(".views svg[data-ready]"));
  await driver.wait(async () => (await boxes()).length === people.length, 10000);
  await settled();
  for (let round = 1; round <= 2; round++) {
    await click(byText("Znovu rozmístit", "button"));
    await driver.wait(async () => new Set((await boxes()).map((b) => b[1])).size === 5, 5000, "osoby nejsou v pěti generacích");
    await settled();
    const b = await boxes();
    const width = Math.max(...b.map((r) => r[0] + r[2])) - Math.min(...b.map((r) => r[0]));
    assert.ok(width < 6000, `${round}. rozmístění je široké ${width}`);
    for (const [i, p] of b.entries())
      for (const q of b.slice(i + 1)) assert.ok(p[1] !== q[1] || p[0] + p[2] <= q[0] || q[0] + q[2] <= p[0], "boxy se překrývají");
  }
  assert.equal(await invoke("close_tree", {}), null);
});
