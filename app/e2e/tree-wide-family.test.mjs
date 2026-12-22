// Strom Rodina se zaškrtnutím „Širší rodina“: sourozenci a prarodiče obou partnerů, strýcové a tety
// s partnery, bratranci a sestřenice. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, containing, driver, el, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-sirsi-"));
const ged = path.join(dir, "sirsi.ged");
const saved = path.join(dir, "Sirsi.atavia");

/** Osoby: číslo, jméno, pohlaví, rodina, ze které pochází. */
const PEOPLE = [
  [1, "Petr", "M", 1], [2, "Eva", "F", 2], [3, "Adam", "M", 3], [4, "Bára", "F", 3],
  [5, "Jan", "M", 4], [6, "Marie", "F", 5], [7, "Oto", "M", 6], [8, "Ida", "F", null],
  [9, "Karel", "M", null], [10, "Anežka", "F", null], [11, "Emil", "M", 4], [12, "Olga", "F", null],
  [13, "Alois", "M", 7], [14, "Josef", "M", null], [15, "Rozálie", "F", null], [16, "Hugo", "M", 5],
  [17, "Klára", "F", 8], [18, "Viktor", "M", null], [19, "Zdena", "F", 6], [20, "Pavel", "M", 1],
];
/** Rodiny: číslo, muž, žena, datum svatby. */
const FAMILIES = [
  [1, 5, 6, "2 MAY 1920"], [2, 7, 8, ""], [3, 1, 2, "3 JUN 1950"], [4, 9, 10, "4 JUL 1890"],
  [5, 14, 15, ""], [6, 18, null, ""], [7, 11, 12, "5 AUG 1922"], [8, 16, null, ""],
];
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    ...PEOPLE.flatMap(([id, name, sex, from]) => [
      `0 @I${id}@ INDI`, `1 NAME ${name} /Zkušební/`, `1 SEX ${sex}`,
      ...(from ? [`1 FAMC @F${from}@`] : []),
      ...FAMILIES.filter((f) => f[1] === id || f[2] === id).map((f) => `1 FAMS @F${f[0]}@`),
    ]),
    ...FAMILIES.flatMap(([id, husband, wife, date]) => [
      `0 @F${id}@ FAM`,
      ...(husband ? [`1 HUSB @I${husband}@`] : []),
      ...(wife ? [`1 WIFE @I${wife}@`] : []),
      ...(date ? ["1 MARR", `2 DATE ${date}`] : []),
      ...PEOPLE.filter((p) => p[3] === id).map((p) => `1 CHIL @I${p[0]}@`),
    ]),
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "for (const k of ['openLastOnStart', 'recentFiles', 'treeLook', 'treeSettingsOpen']) localStorage.removeItem(k);";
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

/** Boxy na ploše podle křestního jména a jejich rozměr. */
const boxes = () =>
  driver.executeScript(
    `
    const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node"));
    const out = {};
    for (const g of svg?.querySelectorAll("g.node") ?? []) {
      const text = [...g.querySelectorAll("text")].map((t) => t.textContent).join(" ");
      const name = arguments[0].find((n) => text.includes(n));
      const m = g.transform.baseVal.consolidate().matrix;
      const r = g.querySelector("rect.box");
      if (name) out[name] = { x: m.e, y: m.f, w: r.width.baseVal.value, h: r.height.baseVal.value };
    }
    return out;
  `,
    PEOPLE.map((p) => p[1]),
  );
const count = async () => Object.keys(await boxes()).length;

function noOverlap(b) {
  const list = Object.entries(b);
  for (const [i, [n1, p]] of list.entries())
    for (const [n2, q] of list.slice(i + 1))
      assert.ok(p.x + p.w <= q.x || q.x + q.w <= p.x || p.y + p.h <= q.y || q.y + q.h <= p.y, `${n1} a ${n2} se překrývají`);
}

/** Boxy tří a více generací: každá v jednom řádku (`depth`), sourozenci otce před ním, matky za ní. */
function checkRows(b, breadth, depth) {
  noOverlap(b);
  const rows = [
    ["Karel", "Anežka", "Josef", "Rozálie", "Viktor"],
    ["Jan", "Marie", "Oto", "Ida", "Emil", "Olga", "Hugo", "Zdena"],
    ["Petr", "Eva", "Pavel", "Alois", "Klára"],
    ["Adam", "Bára"],
  ];
  for (const r of rows) for (const n of r) assert.equal(b[n][depth], b[r[0]][depth], `řádek ${n}`);
  for (let i = 1; i < rows.length; i++) assert.ok(b[rows[i][0]][depth] > b[rows[i - 1][0]][depth]);
  const order = ["Emil", "Jan", "Marie", "Hugo", "Zdena", "Oto", "Ida"].map((n) => b[n][breadth]);
  assert.deepEqual(order, [...order].sort((p, q) => p - q));
}

test("Širší rodina přidá sourozence, prarodiče, strýce, tety a bratrance a volba se pamatuje", async () => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Sirsi' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Zkušební Petr", "button"), 20000);
  await click(containing("Zkušební Petr", "button"));
  await el(containing("Petr Zkušební", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="family"]'));
  // výchozí: partneři, jejich rodiče a děti
  await driver.wait(async () => (await count()) === 8, 10000);

  await treeLook();
  await click(By.css("input[data-option='wide-family']"));
  await driver.wait(async () => (await count()) === 20, 10000);
  const b = await boxes();
  checkRows(b, "x", "y");
  // Petr a jeho bratr jsou pod středem svých rodičů, Petr blíž k manželce
  assert.ok(b.Pavel.x < b.Petr.x);
  assert.ok(Math.abs((b.Pavel.x + b.Petr.x) / 2 - (b.Jan.x + b.Marie.x) / 2) <= 1);
  assert.equal(JSON.parse(await driver.executeScript("return localStorage.getItem('treeLook')")).wideFamily, true);

  // na šířku jdou generace zleva doprava
  await click(By.xpath("//aside[contains(@class,'tree-settings')]//button[normalize-space(.)='Na šířku']"));
  await driver.wait(async () => {
    const h = await boxes();
    return h.Karel?.x === h.Josef?.x;
  }, 5000);
  checkRows(await boxes(), "y", "x");

  // vypnutí vrátí jen užší rodinu
  await click(By.css("input[data-option='wide-family']"));
  await driver.wait(async () => (await count()) === 8, 10000);
});
