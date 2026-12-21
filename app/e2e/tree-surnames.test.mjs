// Příjmení v boxech stromu: {příjmení} se řídí volbou Jména žen (Nastavení › Vzhled),
// {rodné (po sňatku)} a {po sňatku (rodné)} ukážou druhé příjmení v závorce, jen když
// se liší. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-surnames-"));
const ged = path.join(dir, "prijmeni.ged");
const saved = path.join(dir, "Příjmení.atavia");

writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Marie /Adamová/", "2 _MARNM Nováková", "1 SEX F", "1 FAMS @F1@",
    "0 @I2@ INDI", "1 NAME Petr /Novák/", "1 SEX M", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Eva /Nováková/", "1 SEX F", "1 FAMC @F1@",
    "0 @F1@ FAM", "1 HUSB @I2@", "1 WIFE @I1@", "1 CHIL @I3@",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR =
  "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles'); localStorage.removeItem('treeBox'); localStorage.removeItem('atavia.nameMode');";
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

/** Řádky boxů stromu podle křestního jména. */
const boxes = () =>
  driver.executeScript(
    "const out = {}; for (const g of document.querySelectorAll('.tree svg g.node')) {" +
      " const lines = [...g.querySelectorAll('text')].map((t) => t.textContent.trim()).filter(Boolean);" +
      " out[lines[0]] = lines.slice(1); } return out;",
  );

/** Otevře rodokmen se zadaným vzhledem boxů a volbou Jména žen a ukáže strom Marie. */
async function openWith(lines, birth) {
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Příjmení' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');" +
      "localStorage.setItem('treeBox', JSON.stringify({ lines: arguments[1], auto: true, photo: 'none', wedding: [] }));" +
      "localStorage.setItem('treeBoxAuto', '1');" +
      // strom příbuzenstva bez ohledu na to, co nechal předchozí test
      "localStorage.setItem('treeLook', JSON.stringify({ mode: 'relatives' }));" +
      "if (arguments[2]) localStorage.setItem('atavia.nameMode', 'birth'); else localStorage.removeItem('atavia.nameMode');",
    saved,
    lines.map((text) => ({ text })),
    birth,
  );
  await driver.navigate().refresh();
  await el(containing("Marie", "button"), 20000);
  await click(containing("Marie", "button"));
  await el(containing("Marie", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await settled();
  await driver.wait(async () => Object.keys(await boxes()).length >= 3, 10000, "strom se nevykreslil");
  return boxes();
}

test("příjmení v boxech stromu podle volby Jména žen", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  const lines = ["{jméno}", "{příjmení}", "{rodné příjmení}", "{rodné (po sňatku)}", "{po sňatku (rodné)}"];

  let b = await openWith(lines, false);
  assert.deepEqual(b.Marie, ["Nováková", "Adamová", "Adamová (Nováková)", "Nováková (Adamová)"]);
  // muž: rodné příjmení je jeho příjmení, závorka není
  assert.deepEqual(b.Petr, ["Novák", "Novák", "Novák", "Novák"]);
  // svobodná žena bez rodného příjmení (bez partnera): rodné příjmení je její příjmení, závorka není
  assert.deepEqual(b.Eva, ["Nováková", "Nováková", "Nováková", "Nováková"]);

  b = await openWith(lines, true);
  assert.deepEqual(b.Marie, ["Adamová", "Adamová", "Adamová (Nováková)", "Nováková (Adamová)"]);
  assert.deepEqual(b.Petr, ["Novák", "Novák", "Novák", "Novák"]);
});

test("karta osoby podle volby Jména žen", async () => {
  const card = () => click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Karta osoby']"));
  // rodné příjmení: nadpis Marie Adamová, pod ním drobně „provd. Nováková“,
  // u manžela je partnerka Marie Adamová
  await card();
  await el(byText("Marie Adamová", "h1"));
  await el(containing("provd. Nováková"));
  await click(containing("Novák Petr", "button"));
  await el(byText("Petr Novák", "h1"));
  await el(By.xpath("//button[contains(@class,'chip')]//span[contains(@class,'name')][starts-with(normalize-space(.), 'Marie Adamová')]"));

  // příjmení po sňatku (výchozí): jako dřív
  await openWith(["{jméno}"], false);
  await card();
  await el(byText("Marie Nováková", "h1"));
  await el(containing("rozená Adamová"));
  await click(containing("Novák Petr", "button"));
  await el(byText("Petr Novák", "h1"));
  await el(By.xpath("//button[contains(@class,'chip')]//span[contains(@class,'name')][normalize-space(.)='Marie Nováková']"));
  assert.equal(await invoke("close_tree", {}), null);
});

test("bublina boxu stromu ukáže i druhé příjmení", async () => {
  await openWith(["{jméno}"], false);
  const tips = await driver.executeScript(
    "return [...document.querySelectorAll('.tree svg g.node')].map((g) => g.querySelector(':scope > title, :scope > * > title, title')?.textContent ?? '');",
  );
  assert.ok(tips.some((x) => x.startsWith("Marie Nováková roz. Adamová")), JSON.stringify(tips));
  assert.equal(await invoke("close_tree", {}), null);
});

test("okna, kde jména skládá jádro, se řídí volbou Jména žen a po přepnutí se obnoví", async () => {
  const people = () =>
    driver.executeAsyncScript(
      "const done = arguments[0]; window.__TAURI_INTERNALS__.invoke('calendar_person_list', { root: null, order: 'alphabetical' })" +
        ".then((l) => done(l.groups.flatMap((g) => g.persons.map((p) => p.name))), (e) => done([String(e?.message ?? e)]));",
    );
  // volba uložená z minula platí v jádru hned po spuštění
  await openWith(["{jméno}"], true);
  assert.ok((await people()).includes("Marie Adamová (provd. Nováková)"), String(await people()));

  // vějíř otevřený při přepnutí se načte znovu
  await click(byText("Vějíř", "button"));
// (bublina výseče není viditelný prvek, čte se skriptem)
  const inFan = (name) =>
    driver.wait(
      () => driver.executeScript("return [...document.querySelectorAll('svg title')].some((x) => x.textContent.trim() === arguments[0]);", name),
      10000,
      `ve vějíři není ${name}`,
    );
  await inFan("Marie Adamová");
  await click(By.css(".sort-button"));
  await click(By.xpath("(//input[@name='name-mode'])[1]"));
  await inFan("Marie Nováková");
  assert.ok((await people()).includes("Marie Nováková (roz. Adamová)"), String(await people()));
  assert.equal(await invoke("close_tree", {}), null);
});
