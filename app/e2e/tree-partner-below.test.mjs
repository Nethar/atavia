// Potomci s partnerem pod osobou (jako „Rozrod rodu“ v Ancestry 1): partner pod potomkem,
// mezi nimi spojnice svazku a děti pod partnerem. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, containing, driver, el, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-rozrod-"));
const ged = path.join(dir, "rozrod.ged");
const saved = path.join(dir, "Rozrod.atavia");

writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Jan /Rodový/", "1 SEX M", "1 FAMS @F1@",
    "0 @I2@ INDI", "1 NAME Marie /Rodová/", "1 SEX F", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Petr /Rodový/", "1 SEX M", "1 FAMC @F1@", "1 FAMS @F2@", "1 FAMS @F3@",
    "0 @I4@ INDI", "1 NAME Eva /Rodová/", "1 SEX F", "1 FAMC @F1@",
    "0 @I5@ INDI", "1 NAME Anna /Rodová/", "1 SEX F", "1 FAMS @F2@",
    "0 @I6@ INDI", "1 NAME Klára /Rodová/", "1 SEX F", "1 FAMS @F3@",
    "0 @I7@ INDI", "1 NAME Tomáš /Rodový/", "1 SEX M", "1 FAMC @F2@",
    "0 @I8@ INDI", "1 NAME Emil /Rodový/", "1 SEX M", "1 FAMC @F3@",
    "0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 MARR", "2 DATE 1 MAY 1900", "1 CHIL @I3@", "1 CHIL @I4@",
    "0 @F2@ FAM", "1 HUSB @I3@", "1 WIFE @I5@", "1 CHIL @I7@",
    "0 @F3@ FAM", "1 HUSB @I3@", "1 WIFE @I6@", "1 CHIL @I8@",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles'); localStorage.removeItem('treeLook');";
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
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

/** Boxy na ploše podle křestního jména: střed vodorovně a horní okraj. */
const boxes = () =>
  driver.executeScript(`
    const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node"));
    const out = {};
    for (const g of svg.querySelectorAll("g.node")) {
      const text = [...g.querySelectorAll("text")].map((t) => t.textContent).join(" ");
      const first = ["Jan", "Marie", "Petr", "Eva", "Anna", "Klára", "Tomáš", "Emil"].find((n) => text.includes(n));
      const m = g.transform.baseVal.consolidate()?.matrix;
      const w = g.querySelector("rect.box").width.baseVal.value;
      if (first) out[first] = { x: Math.round(m.e + w / 2), y: Math.round(m.f) };
    }
    out.badges = svg.querySelectorAll("g.union-badge").length;
    return out;
  `);

test("potomci: partner pod osobou, děti pod partnerem, volba se pamatuje", async () => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {} }), null);
  assert.equal(await invoke("save_tree_as", { path: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Rozrod' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Rodový Jan", "button"), 20000);
  await click(containing("Rodový Jan", "button"));
  await el(containing("Jan Rodový", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="descendants"]'));
  await driver.wait(async () => Object.keys(await boxes()).length >= 9, 10000);

  // výchozí: partner vedle osoby
  let b = await boxes();
  assert.equal(b.Marie.y, b.Jan.y);

  await click(By.xpath("//button[contains(normalize-space(.),'Vzhled')]"));
  await click(By.css("input[data-option='partner-below']"));
  await driver.wait(async () => (await boxes()).Marie.y > (await boxes()).Jan.y, 5000);
  b = await boxes();
  // Marie pod Janem, děti pod Marií
  assert.ok(b.Marie.y > b.Jan.y);
  assert.ok(b.Petr.y > b.Marie.y && b.Eva.y === b.Petr.y);
  assert.ok(Math.abs(b.Marie.x - (b.Petr.x + b.Eva.x) / 2) <= 2, "Marie je nad středem svých dětí");
  // Petr má dva svazky: obě manželky pod ním vedle sebe, každá nad svým dítětem
  assert.equal(b.Anna.y, b.Klára.y);
  assert.ok(b.Anna.y > b.Petr.y);
  assert.ok(Math.abs(b.Anna.x - b.Tomáš.x) <= 2 && Math.abs(b.Klára.x - b.Emil.x) <= 2);
  assert.ok(b.Anna.x < b.Petr.x && b.Klára.x > b.Petr.x);
  assert.equal(b.badges, 2);

  assert.equal(JSON.parse(await driver.executeScript("return localStorage.getItem('treeLook')")).partnerBelow, true);
});
