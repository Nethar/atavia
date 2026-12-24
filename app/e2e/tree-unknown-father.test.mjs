// „Otec neznámý“ zapsaný na kartě je vidět ve všech stromech i ve vějíři jako rámeček na místě
// otce, takže se nesplete s otcem, který jen není vyplněný. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, click, containing, driver, editLayout, el, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-neznamy-"));
const ged = path.join(dir, "neznamy.ged");
const saved = path.join(dir, "Neznamy.atavia");
// Petr: adoptivní otec Jan, vlastní matka Marie; Marie zná jen matku Olgu; Olga nemá ani matku.
// Všichni tři mají otce neznámého. Eva (Petrova partnerka) jen nemá rodiče vyplněné.
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Petr /Zkušební/", "1 SEX M", "1 _FATHER_UNKNOWN Y", "1 FAMC @F1@", "1 FAMS @F3@",
    "0 @I2@ INDI", "1 NAME Jan /Zkušební/", "1 SEX M", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Marie /Zkušební/", "1 SEX F", "1 _FATHER_UNKNOWN Y", "1 FAMC @F2@", "1 FAMS @F1@",
    "0 @I4@ INDI", "1 NAME Olga /Zkušební/", "1 SEX F", "1 _FATHER_UNKNOWN Y", "1 FAMS @F2@",
    "0 @I5@ INDI", "1 NAME Eva /Zkušební/", "1 SEX F", "1 FAMS @F3@",
    "0 @I6@ INDI", "1 NAME Ivo /Zkušební/", "1 SEX M", "1 FAMC @F3@",
    "0 @F1@ FAM", "1 HUSB @I2@", "1 WIFE @I3@", "1 CHIL @I1@", "2 _FREL adopted", "2 _MREL birth",
    "0 @F2@ FAM", "1 WIFE @I4@", "1 CHIL @I3@",
    "0 @F3@ FAM", "1 HUSB @I1@", "1 WIFE @I5@", "1 CHIL @I6@",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "for (const k of ['openLastOnStart', 'recentFiles', 'treeLook', 'fanLook', 'treeSettingsOpen']) localStorage.removeItem(k);";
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
const mode = (m) => click(By.css(`button[data-mode="${m}"]`));
const option = (name) => click(By.css(`input[data-option='${name}']`));
/** Texty rámečků „otec neznámý“ a počet prázdných míst v zobrazeném stromu. */
const boxes = () =>
  driver.executeScript(
    "return [[...document.querySelectorAll('.canvas svg g.blank.unknown')].map((g) => g.textContent.trim()), document.querySelectorAll('.canvas svg g.blank:not(.unknown)').length]",
  );
async function shows(unknown, empty = 0) {
  let last;
  const expected = [Array(unknown).fill("otec neznámý"), empty];
  await driver
    .wait(async () => JSON.stringify((last = await boxes())) === JSON.stringify(expected), 10000)
    .catch(() => assert.deepEqual(last, expected));
}
async function open(name) {
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Karta osoby']"));
  await click(containing(`Zkušební ${name}`, "button"));
  await el(containing(`${name} Zkušební`, "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
}

test("neznámý otec má ve stromech rámeček na svém místě", async () => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Neznamy' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Zkušební Petr", "button"), 20000);
  await open("Petr");
  await ancestorsTree();
  // Petr, Marie i Olga; adoptivní otec se nekreslí
  await shows(3);
  assert.equal((await driver.findElements(By.css(".canvas svg g.node"))).length, 3);
  // Co je doložené: rámeček nemá řádky N a Z a u jeho svazku se svatba nehledá
  await treeLook();
  await option("evidence");
  await shows(3);
  await option("evidence");
  // místa pro neznámé předky nad neznámým otcem nepokračují: jen Olžina matka a její rodiče
  await option("blanks");
  await shows(3, 3);
  await option("blanks");
  await mode("relatives");
  await shows(3);
  await mode("family");
  await shows(1);
  await option("wide-family");
  await shows(2);
  await option("wide-family");
  // Upravit rozložení: rámečky přejdou jako komentáře připojené čarou k matce, nebo k dítěti bez matky
  await ancestorsTree();
  await shows(3);
  await editLayout();
  await driver.wait(async () => (await driver.findElements(By.css(".views svg g.comment"))).length === 3, 10000);
  const view = await driver.executeScript(
    "return [[...document.querySelectorAll('.views svg g.comment')].map((g) => g.textContent.trim()), [...document.querySelectorAll('.views svg path.edge.manual')].filter((p) => getComputedStyle(p).stroke !== 'none').length, document.querySelectorAll('.views svg g.node').length]",
  );
  assert.deepEqual(view, [Array(3).fill("otec neznámý"), 3, 3]);
  // Olga má dítě s neznámým otcem: rámeček stojí na místě partnera
  await open("Olga");
  await mode("descendants");
  await shows(1);
});

test("vějíř napíše neznámého otce do jeho výseče", async () => {
  await open("Petr");
  await mode("fan");
  const texts = () =>
    driver.executeScript(
      "return [...document.querySelectorAll('.canvas svg g.segment, svg g.segment')].filter((g) => /neznámý/.test(g.textContent)).map((g) => g.dataset.number).join(' ')",
    );
  await driver.wait(async () => (await texts()) === "2 6 14", 10000);
});
