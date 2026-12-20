// Ztráta předků: tentýž předek je ve stromu předků víckrát (rodiče jsou bratranec
// a sestřenice). Strom se musí vykreslit, opakovaný předek má značku s číslem a jeho
// předci se neopakují; přepnutí na šířku i přidání generace strom překreslí.
// Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, byText, click, containing, driver, el, settled, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-collapse-"));
const ged = path.join(dir, "ztrata.ged");
const saved = path.join(dir, "Ztráta předků.atavia");

// Rudolf (1) má otce Františka (2) a matku Barboru (3). Otec Františka Karel (4)
// a otec Barbory Josef (6) jsou bratři, synové Václava (8) a Rosálie (9); Václav má
// ještě rodiče Tomáše (10) a Kateřinu (11).
const people = [
  [1, "Rudolf", "Opakovaný", "M", 1924, 1],
  [2, "František", "Opakovaný", "M", 1896, 2],
  [3, "Barbora", "Nová", "F", 1899, 3],
  [4, "Karel", "Opakovaný", "M", 1868, 4],
  [5, "Marie", "Veselá", "F", 1871, null],
  [6, "Josef", "Opakovaný", "M", 1871, 4],
  [7, "Anna", "Marková", "F", 1874, null],
  [8, "Václav", "Opakovaný", "M", 1843, 5],
  [9, "Rosálie", "Dvořáková", "F", 1846, null],
  [10, "Tomáš", "Opakovaný", "M", 1815, null],
  [11, "Kateřina", "Pokorná", "F", 1818, null],
];
const families = [
  [1, 2, 3, [1]],
  [2, 4, 5, [2]],
  [3, 6, 7, [3]],
  [4, 8, 9, [4, 6]],
  [5, 10, 11, [8]],
];
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (const [id, given, surname, sex, year, famc] of people) {
  lines.push(`0 @I${id}@ INDI`, `1 NAME ${given} /${surname}/`, `1 SEX ${sex}`, "1 BIRT", `2 DATE ${year}`);
  if (famc) lines.push(`1 FAMC @F${famc}@`);
  for (const [f, h, w] of families) if (h === id || w === id) lines.push(`1 FAMS @F${f}@`);
}
for (const [f, h, w, kids] of families) {
  lines.push(`0 @F${f}@ FAM`, `1 HUSB @I${h}@`, `1 WIFE @I${w}@`, ...kids.map((k) => `1 CHIL @I${k}@`));
}
lines.push("0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');";
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
  // Windows nedovolí smazat soubor, který má program otevřený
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

/** Boxy stromu: jméno, číslo značky ztráty předků a zda jde o opakovaný výskyt. */
const boxes = () =>
  driver.executeScript(
    "return [...document.querySelectorAll('.tree svg g.node')].map((g) => ({" +
      " name: [...g.querySelectorAll('text')].map((t) => t.textContent).join(' ')," +
      " dup: g.querySelector('.dup text')?.textContent ?? null," +
      " repeat: !!g.querySelector('rect.box.repeat')," +
      " x: g.transform.baseVal.consolidate()?.matrix.e ?? 0 }));",
  );

test("Ztráta předků: strom se vykreslí a opakovaný předek má značku", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Ztráta předků' }]));" +
      "localStorage.setItem('openLastOnStart', 'true'); localStorage.removeItem('treeLook');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Opakovaný Rudolf", "button"), 20000);
  await click(containing("Opakovaný Rudolf", "button"));
  await el(containing("Rudolf Opakovaný", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await ancestorsTree();
  await settled();

  let all = await boxes();
  // Rudolf, rodiče, 4 prarodiče, Václav s Rosálií dvakrát (u Karla i u Josefa)
  // a Václavovi rodiče jen jednou
  assert.equal(all.length, 13, JSON.stringify(all));
  assert.equal(all.filter((b) => b.name.includes("Tomáš")).length, 1);
  const vaclav = all.filter((b) => b.name.includes("Václav"));
  assert.equal(vaclav.length, 2);
  assert.ok(vaclav[0].dup && vaclav[0].dup === vaclav[1].dup, "oba boxy Václava mají stejné číslo");
  assert.equal(vaclav.filter((b) => b.repeat).length, 1, "druhý výskyt je jen odkaz");
  assert.equal(all.filter((b) => b.dup).length, 4);

  // přidání generace i přepnutí na šířku strom překreslí
  await click(By.css("button[aria-label='O generaci předků více']"));
  await settled();
  const before = await boxes();
  await treeLook();
  await click(byText("Na šířku", "button"));
  await settled();
  all = await boxes();
  assert.equal(all.length, before.length);
  assert.notDeepEqual(
    all.map((b) => b.x),
    before.map((b) => b.x),
    "na šířku se boxy přeskládají",
  );
  await click(byText("Na výšku", "button"));
  // soubor se zavře, aby ho šlo na Windows smazat
  assert.equal(await invoke("close_tree", {}), null);
});
