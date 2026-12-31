// „+“ (přidat rodiče) na boxu ve stromu mají jen osoby, kterým rodič chybí, i když strom jejich rodiče
// nekreslí (partneři, prarodiče, děti s partnery). Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, click, containing, driver, el, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-rodice-"));
const ged = path.join(dir, "rodice.ged");
const saved = path.join(dir, "Rodice.atavia");

/** Osoby: číslo, jméno, pohlaví, rodina, ze které pochází. */
const PEOPLE = [
  [1, "Petr", "M", 1], [2, "Eva", "F", 2], [3, "Adam", "M", 3], [4, "Bára", "F", 4],
  [5, "Jan", "M", 5], [6, "Marie", "F", null], [7, "Oto", "M", 8], [8, "Ida", "F", null],
  [9, "Karel", "M", null], [10, "Anežka", "F", 6], [11, "Pavel", "M", 1], [12, "Olga", "F", 7],
  [13, "Viktor", "M", null], [14, "Zdena", "F", null], [15, "Hugo", "M", null], [16, "Klára", "F", null],
  [17, "Alois", "M", null], [18, "Emil", "M", null], [19, "Rozálie", "F", null],
];
/** Rodiny: číslo, muž, žena. Olga (rodina 7) má zapsaného jen otce. */
const FAMILIES = [
  [1, 5, 6], [2, 7, 8], [3, 1, 2], [4, 13, 14], [5, 9, 10], [6, 15, 16], [7, 17, null], [8, 18, 19], [9, 3, 4], [10, 11, 12],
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
    ...FAMILIES.flatMap(([id, husband, wife]) => [
      `0 @F${id}@ FAM`,
      ...(husband ? [`1 HUSB @I${husband}@`] : []),
      ...(wife ? [`1 WIFE @I${wife}@`] : []),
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

/** Najede postupně na každý box stromu a vrátí jména: všechna a ta, u kterých je „+“ pro rodiče. */
const offers = () =>
  driver.executeAsyncScript(
    `
    const done = arguments[arguments.length - 1];
    const wait = () => new Promise((r) => setTimeout(r, 60));
    (async () => {
      const all = [], plus = [];
      const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node"));
      for (const g of [...svg.querySelectorAll("g.node")]) {
        const text = [...g.querySelectorAll("text")].map((t) => t.textContent).join(" ");
        const name = arguments[0].find((n) => text.includes(n));
        all.push(name);
        g.dispatchEvent(new PointerEvent("pointerenter"));
        await wait();
        const marked = !svg.querySelector("[data-hover-add='child']");
        if (svg.querySelector(marked ? "[data-add='parent']" : "[data-hover-add='parent']")) plus.push(name);
        g.dispatchEvent(new PointerEvent("pointerleave"));
        await new Promise((r) => setTimeout(r, 400));
      }
      return { all: all.sort(), plus: plus.sort() };
    })().then(done, (e) => done({ error: String(e) }));
  `,
    PEOPLE.map((p) => p[1]),
  );

/** Počká na strom s `count` boxy a porovná, komu nabízí rodiče. */
async function check(label, count, want) {
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length === count, 10000, label);
  const got = await offers();
  assert.equal(got.error, undefined);
  assert.deepEqual(got.plus, want.sort(), `${label}: ${got.all.join(", ")}`);
}

test("„+“ pro rodiče je jen u osob, kterým rodič opravdu chybí", async (t) => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Rodice' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(containing("Zkušební Petr", "button"));
  await el(containing("Petr Zkušební", "h1"));
  await click(By.css("[data-view=tree]"));

  // Eva i Bára rodiče mají, ve stromu potomků ale nejsou vidět
  await t.test("Potomci", async () => {
    await click(By.css('button[data-mode="descendants"]'));
    await check("Potomci", 4, []);
  });
  // Jan a Oto rodiče mají, Rodina je jen nekreslí
  await t.test("Rodina", async () => {
    await click(By.css('button[data-mode="family"]'));
    await check("Rodina", 7, ["Marie", "Ida"]);
  });
  await t.test("Širší rodina", async () => {
    await treeLook();
    await click(By.css("input[data-option='wide-family']"));
    await check("Širší rodina", 12, ["Marie", "Ida", "Karel", "Emil", "Rozálie"]);
    await click(By.css("input[data-option='wide-family']"));
  });
  await t.test("Příbuzenstvo", async () => {
    await click(By.css('button[data-mode="relatives"]'));
    // Olga má jen otce: „+“ zůstává a přidá matku
    await check("Příbuzenstvo", 12, ["Marie", "Karel", "Hugo", "Klára", "Olga"]);
  });
  await t.test("Předci", async () => {
    await ancestorsTree();
    await check("Předci", 7, ["Marie", "Karel", "Hugo", "Klára"]);
  });
});
