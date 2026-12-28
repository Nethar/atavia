// Průchod programem nad schválně divokým rodokmenem: opakované svatby téhož páru, sňatky mezi
// příbuznými, dvojí narození, neznámí rodiče, dítě ve více rodinách, osoby bez jména. Karta každé
// osoby, všechny stromy a všechna okna z nabídek se musí vykreslit. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, click, driver, el, settled, useApp } from "./helpers.mjs";
import { closeAll, problems, walkMenus, watchErrors } from "./smoke-common.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-divoky-"));
const ged = path.join(dir, "divoky.ged");
const saved = path.join(dir, "Divoký.atavia");

/** Rodiny: [otec, matka, děti, řádky svazku]. */
const families = [
  // tatáž dvojice třikrát, stejné děti ve všech svazcích
  [1, 2, [3, 4], ["1 MARR", "2 DATE 3 DEC 1838", "1 DIV", "2 DATE 1840"]],
  [1, 2, [3, 4, 5], ["1 MARR", "2 DATE 1842", "1 MARR", "2 DATE 1842"]],
  [1, 2, [3], []],
  // matka jedné z dětí je i druhou ženou otce; nevlastní sourozenci
  [1, 6, [7], ["1 MARR"]],
  // sňatek vlastních sourozenců a jejich dítě
  [3, 4, [8], ["1 MARR", "2 DATE ABT 1860"]],
  // sňatek strýce s neteří, bratranec se sestřenicí
  [5, 8, [9, 10], ["1 MARR", "2 DATE BET 1880 AND 1885"]],
  [9, 10, [11], []],
  // jen jeden rodič, svazek bez dětí, rodina bez rodičů, svazek s osobou beze jména
  [null, 11, [12], []],
  [7, 11, [], ["1 MARR"]],
  [null, null, [13, 14], []],
  [12, 15, [16], []],
  // dítě se dvěma páry rodičů (vlastní a adoptivní)
  [13, 14, [16], []],
  // muž s mnoha svazky
  ...Array.from({ length: 9 }, (_, i) => [17, 18 + i, [30 + i], ["1 MARR", `2 DATE ${1900 + i}`]]),
];
const extra = {
  1: ["1 BIRT", "2 DATE 1815", "2 PLAC Horní Lhota", "1 BIRT", "2 DATE 1816", "2 PLAC Horní Lhota", "1 DEAT", "2 DATE 1890", "1 DEAT", "2 DATE 1891"],
  3: ["1 BIRT", "2 DATE 31 FEB 1840", "1 OCCU rolník", "1 OCCU rolník", "1 RESI", "2 PLAC Horní Lhota", "1 RESI", "2 PLAC Horní Lhota", "1 NOTE stejná poznámka", "1 NOTE stejná poznámka"],
  // smrt před narozením
  8: ["1 BIRT", "2 DATE 1861", "1 DEAT", "2 DATE 1850"],
  9: ["1 NAME Karel /Jiný/", "1 NAME Karel /Jiný/", "1 FACT modrá", "2 TYPE Barva očí", "1 FACT modrá", "2 TYPE Barva očí"],
};
const names = { 13: "", 15: null, 16: "<b>Ab & \"c\"</b> /D'Or/", 17: `${"Maxmilián ".repeat(12)}/${"Dlouhý".repeat(12)}/` };
const women = new Set([2, 4, 6, 8, 10, 11, 14, 18, 19, 20, 21, 22, 23, 24, 25, 26]);
const ids = [...new Set([...Array.from({ length: 26 }, (_, i) => i + 1), ...families.flatMap((f) => f[2])])];
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    ...ids.flatMap((id) => [
      `0 @I${id}@ INDI`,
      ...(names[id] === null ? [] : [`1 NAME ${names[id] ?? `Osoba${id} /Divoký/`}`]),
      ...(id === 15 ? [] : [`1 SEX ${women.has(id) ? "F" : "M"}`]),
      ...(extra[id] ?? []),
      ...families.flatMap(([f, m, children], n) => [
        ...(f === id || m === id ? [`1 FAMS @F${n}@`] : []),
        ...(children.includes(id) ? [`1 FAMC @F${n}@`] : []),
      ]),
    ]),
    ...families.flatMap(([f, m, children, lines], n) => [
      `0 @F${n}@ FAM`,
      ...(f ? [`1 HUSB @I${f}@`] : []),
      ...(m ? [`1 WIFE @I${m}@`] : []),
      ...children.map((c) => `1 CHIL @I${c}@`),
      ...lines,
    ]),
    "0 TRLR",
  ].join("\n") + "\n",
);

const invoke = (cmd, args = {}) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

after(async () => {
  await driver?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');").catch(() => {});
  await (driver ? invoke("close_tree") : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp({ inlineCard: true });

const PEOPLE = "ul.people li > button";
/** Klikne na n-tou osobu seznamu a počká, až se okno ustálí; vrátí její jméno. */
async function person(n) {
  const name = await driver.executeScript("const b = document.querySelectorAll(arguments[0])[arguments[1]]; b.click(); return b.dataset.name;", PEOPLE, n);
  await settled(1000);
  return name;
}
const count = () => driver.executeScript("return document.querySelectorAll(arguments[0]).length", PEOPLE);
const tab = (name) => click(By.xpath(`//div[contains(@class,'tabs')]/button[normalize-space(.)='${name}']`));

test("karta každé osoby se vykreslí", { timeout: 240000 }, async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Divoký' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(By.css(PEOPLE), 20000);
  await watchErrors();
  const found = [];
  const n = await count();
  assert.ok(n >= 20, `v seznamu je jen ${n} osob`);
  for (let i = 0; i < n; i++) {
    const name = await person(i);
    found.push(...(await problems(`karta ${name}`)));
    assert.ok(await driver.executeScript("return !!document.querySelector('.detail h1')"), `karta ${name} se neukázala`);
  }
  assert.deepEqual(found, []);
});

test("všechny druhy stromu od různých osob", { timeout: 240000 }, async () => {
  await tab("Strom");
  const found = [];
  for (const mode of ["ancestors", "descendants", "relatives", "family"]) {
    if (mode === "ancestors") await ancestorsTree();
    else await click(By.css(`button[data-mode="${mode}"]`));
    for (let i = 0; i < 14; i += 2) {
      const name = await person(i);
      found.push(...(await problems(`strom ${mode}, ${name}`)));
    }
  }
  assert.deepEqual(found, []);
  await tab("Karta osoby");
});

test("všechna okna z nabídek", { timeout: 300000 }, async () => {
  await person(0);
  await closeAll();
  assert.deepEqual(await walkMenus(["Rodokmen", "Tisk a export", "Kontrola", "Přehledy"]), []);
});
