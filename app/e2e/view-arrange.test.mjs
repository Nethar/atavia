// Moje stromy: Znovu rozmístit postaví každého pod jeho vlastní rodiče (jako vývod),
// a panel nastavení upraveného stromu mění jen jeho vzhled a přenáší ho do výchozího a zpět. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, byText, click, containing, driver, el, gone, inModal, settled, editLayout, treeLook, useApp } from "./helpers.mjs";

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
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Vývod' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Dlouhý Tomáš", "button"), 20000);
  await click(containing("Dlouhý Tomáš", "button"));
  await el(containing("Tomáš Dlouhý", "h1"));
  await click(By.css("[data-view=tree]"));
  await ancestorsTree();
  await settled();
  await editLayout();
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

/** Vybere v panelu Nastavení stromu položku seznamu nebo zapíše hodnotu pole. */
const choose = async (option, value, event = "change") =>
  driver.executeScript(
    "arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event(arguments[2], { bubbles: true }))",
    await el(By.css(`aside.tree-settings [data-option='${option}']`)),
    value,
    event,
  );
const stored = () => driver.executeScript("return JSON.parse(localStorage.getItem('treeBox') ?? '{}')");
/** Vzhled uložený v rodokmenu u otevřeného stromu. */
const savedBox = () =>
  driver.executeAsyncScript(`
    const done = arguments[arguments.length - 1];
    const call = window.__TAURI_INTERNALS__.invoke;
    call("list_views").then((l) => call("get_view", { id: l[0].id })).then((v) => done(v.data.options.box ?? null), (e) => done(String(e)));
  `);

test("Nastavení upraveného stromu: vlastní vzhled a přenos výchozího oběma směry", async () => {
  await driver.executeScript("localStorage.removeItem('treeBoxOwnView')");
  if ((await driver.findElements(By.css("aside.tree-settings"))).length) await click(By.css("[data-tree-settings]"));
  await gone(By.css("aside.tree-settings"));
  await treeLook();
  await settled();
  // celý strom zůstane vidět i vedle panelu
  assert.ok(
    await driver.executeScript(`
      const right = document.querySelector("aside.tree-settings").getBoundingClientRect().left;
      return [...document.querySelectorAll(".views g.node")].every((g) => g.getBoundingClientRect().right <= right);
    `),
    "panel nezakrývá strom",
  );
  const before = await stored();
  // změna je hned ve stromu a uloží se jen k němu
  await choose("font", "serif");
  await driver.wait(async () => (await savedBox()).font === "serif", 5000);
  assert.deepEqual(await stored(), before, "výchozí vzhled se nezměnil");
  // rychlé změny barvy se uloží jednou, poslední hodnotou
  await click(By.css("aside.tree-settings [data-option='panel-alt-gen']"));
  await driver.wait(async () => (await savedBox()).altGen, 5000);
  await driver.executeScript(`
    const c = document.querySelector("aside.tree-settings [data-option='alt-color-0']");
    for (const v of ["#ff0000", "#00ff00", "#0000ff"]) { c.value = v; c.dispatchEvent(new Event("input", { bubbles: true })); }
  `);
  await driver.wait(async () => (await savedBox()).altColors?.[0] === "#0000ff", 5000);
  await settled();
  // tažení v paletě je jeden krok historie: jediné Zpět vrátí původní barvy a zůstane střídání
  await click(By.css('button[title^="Zpět:"]'));
  await driver.wait(async () => !(await savedBox()).altColors, 5000);
  assert.equal((await savedBox()).altGen, true);
  await gone(By.css("aside.tree-settings [data-option='alt-colors-reset']"));
  // vlastní řádky v okně Obsah boxů
  await click(By.css("aside.tree-settings [data-edit-content]"));
  await inModal(containing("Platí jen pro tento uložený strom"));
  const line = await inModal(By.css("input[aria-label='Řádek 1']"));
  await line.clear();
  await line.sendKeys("{jméno}");
  await (await inModal(byText("Zavřít", "button"))).click();
  await driver.wait(async () => (await savedBox()).lines[0].text === "{jméno}", 5000);
  // vzhled tohoto stromu jako výchozí
  await click(By.css("[data-make-default]"));
  await el(containing("Tento strom má výchozí vzhled."));
  assert.equal((await stored()).font, "serif");
  assert.deepEqual((await stored()).lines, (await savedBox()).lines);
  // zpět na jiný vzhled a převzetí výchozího
  await choose("font", "");
  await driver.wait(async () => !(await savedBox()).font, 5000);
  await click(By.css("[data-take-default]"));
  await el(containing("Tento strom má výchozí vzhled."));
  await driver.wait(async () => (await savedBox()).font === "serif", 5000);
  // spojnice jdou přepnout i v panelu
  await choose("connectors", "straight");
  await settled();
  await driver.executeScript("localStorage.removeItem('treeBox')");
  assert.equal(await invoke("close_tree", {}), null);
});
