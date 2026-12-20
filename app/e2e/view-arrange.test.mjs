// Moje stromy: Znovu rozmístit postaví každého pod jeho vlastní rodiče (jako vývod),
// a okno Vzhled boxů upraveného stromu přenáší vzhled do výchozího a zpět. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, byText, click, containing, driver, el, inModal, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-arrange-"));
const ged = path.join(dir, "vyvod.ged");
const saved = path.join(dir, "Vývod.atavia");

// Tomáš (7) je syn Petra (5) a Jany (6); Petr je syn Karla (1) a Anny (2), Jana dcera Václava (3) a Marie (4).
const people = [
  [1, "Karel", "Dlouhý", "M", 1880],
  [2, "Anna", "Krátká", "F", 1882],
  [3, "Václav", "Široký", "M", 1881],
  [4, "Marie", "Úzká", "F", 1885],
  [5, "Petr", "Dlouhý", "M", 1910],
  [6, "Jana", "Široká", "F", 1912],
  [7, "Tomáš", "Dlouhý", "M", 1940],
];
const families = [
  [1, 1, 2, [5]],
  [2, 3, 4, [6]],
  [3, 5, 6, [7]],
];
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (const [id, given, surname, sex, year] of people) {
  lines.push(`0 @I${id}@ INDI`, `1 NAME ${given} /${surname}/`, `1 SEX ${sex}`, "1 BIRT", `2 DATE ${year}`);
  for (const [f, h, w, kids] of families) {
    if (h === id || w === id) lines.push(`1 FAMS @F${f}@`);
    if (kids.includes(id)) lines.push(`1 FAMC @F${f}@`);
  }
}
for (const [f, h, w, kids] of families) lines.push(`0 @F${f}@ FAM`, `1 HUSB @I${h}@`, `1 WIFE @I${w}@`, ...kids.map((k) => `1 CHIL @I${k}@`));
lines.push("0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');";
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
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

/** Středy boxů na ploše podle křestního jména. */
const centers = () =>
  driver.executeScript(`
    const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node"));
    const out = {};
    for (const g of svg.querySelectorAll("g.node")) {
      const name = [...g.querySelectorAll("text")].map((t) => t.textContent).join(" ");
      const first = ["Karel", "Anna", "Václav", "Marie", "Petr", "Jana", "Tomáš"].find((n) => name.includes(n));
      const x = g.transform.baseVal.consolidate()?.matrix.e ?? 0;
      if (first) out[first] = x + Number(g.querySelector("rect.box").getAttribute("width")) / 2;
    }
    return out;
  `);

test("Znovu rozmístit: každý pod svými rodiči, svazek se natáhne", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {} }), null);
  assert.equal(await invoke("save_tree_as", { path: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Vývod' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Dlouhý Tomáš", "button"), 20000);
  await click(containing("Dlouhý Tomáš", "button"));
  await el(containing("Tomáš Dlouhý", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await ancestorsTree();
  await settled();
  await click(byText("Upravit rozložení", "button"));
  await el(byText("+ Komentář…", "button"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length === 7, 10000);
  await click(byText("Znovu rozmístit", "button"));
  await settled();
  const c = await centers();
  const near = (a, b) => Math.abs(a - b) <= 12;
  assert.ok(near(c.Petr, (c.Karel + c.Anna) / 2), `Petr pod svými rodiči: ${JSON.stringify(c)}`);
  assert.ok(near(c.Jana, (c.Václav + c.Marie) / 2), `Jana pod svými rodiči: ${JSON.stringify(c)}`);
  assert.ok(near(c.Tomáš, (c.Petr + c.Jana) / 2), `Tomáš pod rodiči: ${JSON.stringify(c)}`);
});

test("Vzhled boxů upraveného stromu: náhledy a přenos výchozího vzhledu", async () => {
  await driver.executeScript("localStorage.removeItem('treeBox')");
  await click(byText("Vzhled…", "button"));
  await (await inModal(byText("Data a místa", "button"))).click();
  await inModal(containing("Vzhled tohoto stromu"));
  await inModal(containing("Výchozí vzhled"));
  const makeDefault = await inModal(byText("Použít jako výchozí pro všechny stromy", "button"));
  assert.equal(await makeDefault.isEnabled(), true);
  await makeDefault.click();
  await inModal(containing("Tento strom má výchozí vzhled."));
  const stored = await driver.executeScript("return JSON.parse(localStorage.getItem('treeBox') ?? '{}')");
  assert.ok(Array.isArray(stored.lines) && stored.lines.length > 0, "výchozí vzhled se uložil");
  // zpět na jiný vzhled a převzetí výchozího
  await (await inModal(byText("Jméno a roky", "button"))).click();
  await (await inModal(byText("Převzít výchozí vzhled", "button"))).click();
  await inModal(containing("Tento strom má výchozí vzhled."));
  await (await inModal(byText("Zavřít", "button"))).click();
  assert.equal(await invoke("close_tree", {}), null);
});
