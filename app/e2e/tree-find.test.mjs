// Najít ve stromu: Ctrl+F nad stromem, tlačítko 🔍 Najít a nabídka na pravém tlačítku.
// Nabízí jen osoby ze zobrazeného stromu, po výběru se plocha posune k boxu a box zabliká.
// Totéž v Moje stromy. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, Key, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-find-"));
const ged = path.join(dir, "hledani.ged");
const saved = path.join(dir, "Hledání ve stromu.atavia");

// Rodiče Adam (1) a Běla (2), děti Cyril (3), Dana (4), Emil (5); Ferdinand (6) do stromu nepatří.
const people = [
  [1, "Adam", "Hledaný", "M", 1900],
  [2, "Běla", "Hledaná", "F", 1902],
  [3, "Cyril", "Hledaný", "M", 1925],
  [4, "Dana", "Hledaná", "F", 1927],
  [5, "Emil", "Hledaný", "M", 1930],
  [6, "Ferdinand", "Cizí", "M", 1931],
];
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (const [id, given, surname, sex, year] of people) {
  lines.push(`0 @I${id}@ INDI`, `1 NAME ${given} /${surname}/`, `1 SEX ${sex}`, "1 BIRT", `2 DATE ${year}`);
  // Běla má rodné příjmení Rodná (hledá se i podle něj)
  if (id === 2) lines.push("1 NAME Běla /Rodná/", "2 TYPE birth");
  if (id <= 2) lines.push("1 FAMS @F1@");
  if (id >= 3 && id <= 5) lines.push("1 FAMC @F1@");
}
lines.push("0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 CHIL @I3@", "1 CHIL @I4@", "1 CHIL @I5@", "0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');";
const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );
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

const findInput = By.css("[data-tree-find] input");
const options = async () => Promise.all((await driver.findElements(By.css("[data-tree-find] li .name"))).map((e) => e.getText()));
/** Posun plochy (transform skupiny s boxy) a počet boxů. */
const plane = () =>
  driver.executeScript(`
    const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node") && s.getClientRects().length);
    return { transform: svg.querySelector(":scope > g").getAttribute("transform"), nodes: svg.querySelectorAll("g.node").length };
  `);
const flashed = () => driver.executeScript("return [...document.querySelectorAll('g.node.flash')].map((g) => g.textContent)");
const ctrlF = () => driver.actions().keyDown(Key.CONTROL).sendKeys("f").keyUp(Key.CONTROL).perform();

test("strom: Ctrl+F nabízí jen osoby ze stromu, výběr posune plochu a box zabliká", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Hledání' }]));" +
      "localStorage.setItem('openLastOnStart', 'true'); localStorage.removeItem('treeLook');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Hledaný Adam", "button"), 20000);
  await click(containing("Hledaný Adam", "button"));
  await el(containing("Adam Hledaný", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="descendants"]'));
  await settled();
  const before = await plane();
  assert.equal(before.nodes, 5);

  await ctrlF();
  const input = await el(findInput);
  assert.equal(await driver.executeScript("return document.activeElement === arguments[0]", input), true);
  // Ferdinand v rodokmenu je, ale ve stromu ne
  await input.sendKeys("ferd");
  await el(By.css("[data-tree-find] .none"));
  await input.sendKeys(Key.BACK_SPACE, Key.BACK_SPACE, Key.BACK_SPACE, Key.BACK_SPACE);
  await gone(By.css("[data-tree-find] .none"));
  // podle rodného příjmení, i když box ukazuje příjmení po sňatku
  await input.sendKeys("rodn");
  await driver.wait(async () => (await options()).length === 1, 5000);
  assert.ok((await options())[0].includes("Běla"), JSON.stringify(await options()));
  for (let i = 0; i < 4; i++) await input.sendKeys(Key.BACK_SPACE);
  await driver.wait(async () => (await options()).length === 0, 5000);
  await input.sendKeys("hledan");
  await driver.wait(async () => (await options()).length === 5, 5000);
  // každé slovo musí sedět („hledan cyril“ najde jen Cyrila)
  await input.sendKeys(" cyril");
  await driver.wait(async () => (await options()).length === 1, 5000);
  assert.deepEqual(await options(), ["Cyril Hledaný"]);
  await input.sendKeys(Key.ENTER);
  await gone(findInput);
  await driver.wait(async () => (await flashed()).some((t) => t.includes("Cyril")), 5000);
  await settled();
  const afterPick = await plane();
  assert.equal(afterPick.nodes, 5, "strom se nepřekreslil");
  assert.notEqual(afterPick.transform, before.transform, "plocha se posunula k boxu");
  // výchozí osoba stromu se nezměnila
  const root = await driver.executeScript("return document.querySelector('.canvas g.node.root')?.textContent ?? ''");
  assert.ok(root.includes("Adam"), root);
});

test("strom: tlačítko 🔍 Najít a nabídka na pravém tlačítku", async () => {
  await click(By.css("[data-tree-find-open]"));
  await el(findInput);
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(findInput);
  const svg = await el(By.css(".canvas > svg"));
  // prázdné místo v levém horním rohu plochy (uprostřed je teď box)
  const r = await svg.getRect();
  await driver.actions().move({ origin: svg, x: Math.round(-r.width / 2 + 12), y: Math.round(-r.height / 2 + 12) }).contextClick().perform();
  await click(containing("Najít ve stromu…", "button"));
  await el(findInput);
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(findInput);
});

test("Moje stromy: Ctrl+F najde osobu v upraveném stromu", async () => {
  await click(byText("Upravit rozložení", "button"));
  await el(byText("+ Komentář…", "button"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length === 5, 10000);
  await settled();
  await ctrlF();
  const input = await el(findInput);
  await input.sendKeys("emil");
  await driver.wait(async () => (await options()).length === 1, 5000);
  await click(By.css("[data-tree-find] li button"));
  await gone(findInput);
  await driver.wait(async () => (await flashed()).some((t) => t.includes("Emil")), 5000);
  assert.equal(await invoke("close_tree", {}), null);
});
