// Svazek s neznámým partnerem a bez dětí (zbyl po smazané duplicitní osobě nebo přišel
// ze starého rodokmenu či GEDCOM) jde odstranit: po odebrání poslední události zmizí sám,
// nebo ho smaže odkaz „smazat svazek“. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-unknown-"));
const ged = path.join(dir, "duplicity.ged");
const saved = path.join(dir, "Duplicity.atavia");

// Jan (1) má dvakrát zapsanou manželku (2 a 3) a s každou totéž dítě (4 a 5).
const people = [
  [1, "Jan", "M", 1660],
  [2, "Lidmila", "F", 1665],
  [3, "Ludmila", "F", 1665],
  [4, "Dorota", "F", 1685],
  [5, "Dora", "F", 1685],
];
const families = [
  [1, 2, 4],
  [2, 3, 5],
];
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (const [id, given, sex, year] of people) {
  lines.push(`0 @I${id}@ INDI`, `1 NAME ${given} /Zkušební/`, `1 SEX ${sex}`, "1 BIRT", `2 DATE ${year}`);
  for (const [f, wife, child] of families) {
    if (id === 1 || id === wife) lines.push(`1 FAMS @F${f}@`);
    if (id === child) lines.push(`1 FAMC @F${f}@`);
  }
}
for (const [f, wife, child] of families) {
  lines.push(`0 @F${f}@ FAM`, "1 HUSB @I1@", `1 WIFE @I${wife}@`, "1 MARR", `2 DATE 168${f}`, `1 CHIL @I${child}@`);
}
lines.push("0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');";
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

const unions = async () => (await driver.findElements(By.css(".unions .union"))).length;
const UNKNOWN = By.xpath("//*[contains(@class,'unions')]//*[contains(@class,'placeholder')][contains(., 'Partner neznámý')]");
const unknownUnion = (label) =>
  By.xpath(`//div[contains(@class,'union')][.//div[contains(@class,'placeholder')][contains(., 'Partner neznámý')]]//button[normalize-space(.)='${label}']`);

test("po smazání manželky zůstane svazek kvůli dítěti a smazat ho nejde", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  // duplicitní manželka: svazek drží dítě
  assert.equal(await invoke("delete_person", { id: 3 }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Duplicity' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(await el(containing("Zkušební Jan", "button"), 20000).then(() => containing("Zkušební Jan", "button")));
  await el(containing("Jan Zkušební", "h1"));
  await el(UNKNOWN);
  assert.equal(await unions(), 2);
  await el(unknownUnion("doplnit partnera"));
  await gone(byText("smazat svazek", "button"));
});

/** Smaže i duplicitní dítě a zobrazí kartu Jana znovu; svazek má už jen sňatek. */
async function onlyWeddingLeft() {
  assert.equal(await invoke("delete_person", { id: 5 }), null);
  await driver.navigate().refresh();
  await el(containing("Zkušební Jan", "button"), 20000);
  await click(containing("Zkušební Jan", "button"));
  await el(UNKNOWN);
  assert.equal(await unions(), 2);
}

test("po odebrání sňatku svazek sám zmizí a Zpět ho vrátí", async () => {
  await onlyWeddingLeft();
  await click(unknownUnion("upravit"));
  await inModal(By.css("[data-row-remove]"));
  await click(By.css('[aria-modal] button[title="Odebrat událost"]'));
  await click(byText("Zavřít", "button"));
  await gone(By.css("[aria-modal]"));
  await settled();
  await gone(UNKNOWN);
  assert.equal(await unions(), 1);
  assert.equal(await invoke("undo", {}), null);
});

test("odkaz smazat svazek ho odstraní i se sňatkem a jde vrátit", async () => {
  await driver.navigate().refresh();
  await el(containing("Zkušební Jan", "button"), 20000);
  await click(containing("Zkušební Jan", "button"));
  await click(unknownUnion("smazat svazek"));
  await gone(UNKNOWN);
  assert.equal(await unions(), 1);
  await click(By.css(".toast.undo button"));
  await el(UNKNOWN);
  assert.equal(await unions(), 2);
});
