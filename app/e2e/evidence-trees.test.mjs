// Co je doložené v Rodině, Příbuzenstvu a Potomcích: řádky N, O, Z mají ve všech podobách stromu
// své místo (nepřekrývají boxy ani čísla svazků) a volba je pro všechny druhy společná. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, settled, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-evidence-trees-"));
const ged = path.join(dir, "svazky.ged");
const saved = path.join(dir, "Svazky.atavia");
// Tomáš (1) má tři partnerky a z posledního svazku neznámou partnerku; strýc Karel (8) dvě
const people = [
  [1, "Tomáš", "M", 1900], [2, "Alena", "F", 1902], [3, "Berta", "F", 1905], [4, "Cecílie", "F", 1910],
  [5, "Otakar", "M", 1870], [6, "Matylda", "F", 1872], [7, "Děda", "M", 1840], [13, "Bába", "F", 1845],
  [8, "Karel", "M", 1868], [9, "Hana", "F", 1870], [10, "Ida", "F", 1875], [11, "Bratranec", "M", 1895], [12, "Sestřenice", "F", 1901],
  [21, "Dan", "M", 1925], [22, "Eva", "F", 1930], [23, "Filip", "M", 1935], [24, "Gita", "F", 1940], [25, "Vnuk", "M", 1955], [26, "Snacha", "F", 1928],
];
const families = [
  [1, 1, 2, [21], "14 NOV 1922|Rožnov pod Radhoštěm"], [2, 1, 3, [22], "3 MAR 1928|Lhota"], [3, 1, 4, [23], "1934|Dlouhá Ves"], [4, 1, null, [24], ""],
  [5, 5, 6, [1], "1898|Lhota"], [6, 7, 13, [8, 5], "1865|Lhota"], [7, 8, 9, [11], "1893|Lhota"], [8, 8, 10, [12], "1900|Dlouhá Ves"], [9, 21, 26, [25], "1950|Lhota"],
];
const out = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (const [id, given, sex, year] of people) {
  out.push(`0 @I${id}@ INDI`, `1 NAME ${given} /Zkušební/`, `1 SEX ${sex}`, "1 BIRT", `2 DATE ${year}`, "2 PLAC Lhota");
  for (const [f, h, w, kids] of families) {
    if (h === id || w === id) out.push(`1 FAMS @F${f}@`);
    if (kids.includes(id)) out.push(`1 FAMC @F${f}@`);
  }
}
for (const [id, h, w, kids, wed] of families) {
  out.push(`0 @F${id}@ FAM`, ...(h ? [`1 HUSB @I${h}@`] : []), ...(w ? [`1 WIFE @I${w}@`] : []), ...kids.map((k) => `1 CHIL @I${k}@`));
  if (wed) out.push("1 MARR", `2 DATE ${wed.split("|")[0]}`, `2 PLAC ${wed.split("|")[1]}`);
}
writeFileSync(ged, [...out, "0 TRLR", ""].join("\n"));

const CLEAR = "for (const k of ['openLastOnStart', 'recentFiles', 'treeLook', 'treeSettingsOpen']) localStorage.removeItem(k)";
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
  await driver?.executeAsyncScript("const done = arguments[0]; window.__TAURI_INTERNALS__.invoke('close_tree', {}).then(done, done)").catch(() => {});
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

/** Co se ve stromu překrývá (řádky O s boxy, mezi sebou a s čísly svazků) a kolik řádků O je vidět. */
const state = () =>
  driver.executeScript(`
    const svg = document.querySelector(".canvas > svg");
    const rect = (e, what) => { const r = e.getBoundingClientRect(); return { l: r.left, t: r.top, r: r.right, b: r.bottom, what }; };
    const boxes = [...svg.querySelectorAll("g.node")].map((g) => rect(g.querySelector("rect.box"), g.textContent.trim().slice(0, 12)));
    const rows = [...svg.querySelectorAll("g.fact")].filter((g) => !g.closest("g.node")).map((g) => rect(g.querySelector("rect"), g.textContent.trim()));
    const badges = [...svg.querySelectorAll(".union-badge circle")].map((c) => rect(c, "číslo"));
    const hit = (a, b) => a.l < b.r - 0.5 && b.l < a.r - 0.5 && a.t < b.b - 0.5 && b.t < a.b - 0.5;
    const bad = [];
    rows.forEach((r, i) => [...boxes, ...badges, ...rows.slice(i + 1)].forEach((o) => hit(r, o) && bad.push(r.what + " × " + o.what)));
    boxes.forEach((r, i) => boxes.slice(i + 1).forEach((o) => hit(r, o) && bad.push(r.what + " × " + o.what)));
    return { bad, rows: rows.length, boxes: boxes.length };
  `);
const option = async (name, value) =>
  driver.executeScript(
    "const e = arguments[0]; if (e.type === 'checkbox') { if (e.checked !== arguments[1]) e.click(); } else { e.value = arguments[1]; e.dispatchEvent(new Event('change', { bubbles: true })); }",
    await el(By.css(`aside.tree-settings [data-option='${name}']`)),
    value,
  );
const facts = () => driver.executeScript("return document.querySelectorAll('.canvas > svg g.fact').length");
const waitFacts = (on) => driver.wait(async () => (await facts()) > 0 === on, 8000);

test("řádky O mají místo v každé podobě stromu a volba je společná", async () => {
  const failed = await driver.executeAsyncScript(
    "const done = arguments[2]; window.__TAURI_INTERNALS__.invoke('gedcom_import', { path: arguments[0], options: {}, saveTo: arguments[1] }).then(() => done(null), (e) => done(String(e?.message ?? e)))",
    ged,
    saved,
  );
  assert.equal(failed, null);
  await driver.executeScript(CLEAR);
  await driver.executeScript("localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Svazky' }])); localStorage.setItem('openLastOnStart', 'true');", saved);
  await driver.navigate().refresh();
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Tomáš')]"), 20000);
  await el(containing("Tomáš", "h1"));
  await click(By.css("[data-view=tree]"));
  await el(By.css(".canvas > svg g.node"));
  await treeLook();
  const problems = [];
  const look = async (name, rows) => {
    for (const orientation of ["Na výšku", "Na šířku"]) {
      await click(byText(orientation, "button"));
      for (const older of ["first", "last"]) {
        await option("direction", older);
        await settled();
        const s = await state();
        if (s.bad.length || s.rows !== rows) problems.push({ name, orientation, older, ...s });
      }
    }
  };
  for (const [kind, rows] of [["descendants", 5], ["relatives", 7], ["family", 2]]) {
    await click(By.css(`button[data-mode="${kind}"]`));
    // zapne se jednou, další druhy stromu ji mají také
    if (kind === "descendants") {
      await waitFacts(false);
      await click(By.css("[data-option=evidence]"));
    }
    await waitFacts(true);
    await look(kind, rows);
    if (kind === "descendants") {
      await option("partner-below", true);
      await look("partner-pod", rows);
      await option("connectors", "slanted");
      await look("partner-pod-sikme", rows);
      await option("connectors", "square");
      await option("partner-below", false);
    }
    if (kind === "family") {
      await option("wide-family", true);
      await look("sirsi", 5);
    }
  }
  assert.deepEqual(problems, []);
  // vypnutí v Rodině platí i pro ostatní stromy; Vějíř tlačítko nemá
  await click(By.css("[data-option=evidence]"));
  await waitFacts(false);
  await click(By.css('button[data-mode="descendants"]'));
  await el(By.css("[data-option=evidence][aria-pressed=false]"));
  await settled();
  await waitFacts(false);
  await click(By.css('button[data-mode="fan"]'));
  await gone(By.css("[data-option=evidence]"));
});
