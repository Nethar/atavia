// Výměna rodokmenu, když je na obrazovce strom: strom se překreslí podle nového rodokmenu,
// i když v něm mají osoby stejná čísla jako v předchozím (rodokmen z vybraných osob, jiný soubor,
// kopie s úpravami, obnova ze zálohy). Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, menu, useApp } from "./helpers.mjs";
import { openTool } from "./search-data.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-other-tree-"));

/** Dítě s rodiči (čísla osob 1 až 3) uložené jako .atavia. */
async function family(name, [child, father, mother]) {
  const ged = path.join(dir, `${name}.ged`);
  const saved = path.join(dir, `${name}.atavia`);
  writeFileSync(
    ged,
    ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
      "0 @I1@ INDI", `1 NAME ${child} /${name}/`, "1 SEX M", "1 FAMC @F1@",
      "0 @I2@ INDI", `1 NAME ${father} /${name}/`, "1 SEX M", "1 FAMS @F1@",
      "0 @I3@ INDI", `1 NAME ${mother} /${name}/`, "1 SEX F", "1 FAMS @F1@",
      "0 @F1@ FAM", "1 HUSB @I2@", "1 WIFE @I3@", "1 CHIL @I1@", "0 TRLR"].join("\n") + "\n",
  );
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  return saved;
}

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

after(async () => {
  await driver
    ?.executeScript("for (const k of ['openLastOnStart', 'recentFiles', 'treeLook']) localStorage.removeItem(k);")
    .catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const listItem = (name) => By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.), ${JSON.stringify(name)})]`);
/** Křestní jména v boxech viditelného stromu. */
const inTree = () =>
  driver.executeScript(
    "return [...document.querySelectorAll('svg g.node')].filter((g) => g.getClientRects().length).map((g) => ['Adam', 'Bedřich', 'Cecílie', 'Dalibor', 'Emil', 'Františka'].find((n) => g.textContent.includes(n)) ?? g.textContent).sort().join(', ')",
  );
async function treeShows(names) {
  await driver.wait(async () => (await inTree()) === names, 10000).catch(() => {});
  assert.equal(await inTree(), names);
}
let first, second;

test("nový rodokmen z vybraných osob ukáže ve stromu jen je", async () => {
  second = await family("Druhý", ["Dalibor", "Emil", "Františka"]);
  first = await family("První", ["Adam", "Bedřich", "Cecílie"]);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'První' }, { path: arguments[1], name: 'Druhý' }])); localStorage.setItem('openLastOnStart', 'true');" +
      "localStorage.setItem('treeLook', JSON.stringify({ mode: 'ancestors' }));",
    first,
    second,
  );
  await driver.navigate().refresh();
  await click(listItem("Adam"));
  await click(By.css("[data-view=tree]"));
  await treeShows("Adam, Bedřich, Cecílie");

  await openTool("Nový rodokmen z vybraných osob…");
  await el(containing("Vybráno: 1 z 3"));
  await (await inModal(byText("Vytvořit nový rodokmen (1)", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("1 z 1 osob"));
  await treeShows("Adam");
});

/** Soubor › Naposledy otevřené › soubor. Hledá se jen podle názvu: zpětná lomítka cesty na Windows by XPath nesnesl. */
async function openRecent(file) {
  await menu("Soubor", "Naposledy otevřené");
  await click(By.xpath(`//button[@role='menuitem'][contains(@title, ${JSON.stringify(path.basename(file))})]`));
}

test("jiný rodokmen z nabídky Soubor ukáže ve stromu svoje osoby", async () => {
  await openRecent(first);
  await treeShows("Adam, Bedřich, Cecílie");
  await openRecent(second);
  await el(containing("Dalibor"));
  await treeShows("Dalibor, Emil, Františka");
});

test("obnova ze zálohy ukáže ve stromu osoby ze zálohy", async () => {
  // při otevření vznikla záloha se všemi třemi; po ní se otec smaže
  await driver.actions().contextClick(await el(listItem("Emil"))).perform();
  await click(byText("Smazat osobu", "button"));
  await el(containing("2 z 2 osob"));
  await click(listItem("Dalibor"));
  await click(By.css("[data-view=tree]"));
  await treeShows("Dalibor, Františka");
  await menu("Rodokmen", "Údaje o rodokmenu");
  await click(byText("Zálohy…", "button"));
  await (await inModal(By.xpath(".//li[last()]//button[normalize-space(.)='Obnovit']"))).click();
  await (await inModal(By.xpath(".//div[contains(@class,'confirm')]//button[normalize-space(.)='Obnovit']"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("3 z 3 osob"));
  await treeShows("Dalibor, Emil, Františka");
});
