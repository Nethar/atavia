// Nastavení stromu „Adoptivní, nevlastní a svěřené děti“: vypnuté nechá ve stromech Potomci,
// Příbuzenstvo a Rodina jen vlastní děti a pamatuje se. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, click, containing, driver, el, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-vlastni-"));
const ged = path.join(dir, "vlastni.ged");
const saved = path.join(dir, "Vlastni.atavia");
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Jan /Zkušební/", "1 SEX M", "1 FAMS @F1@",
    "0 @I2@ INDI", "1 NAME Marie /Zkušební/", "1 SEX F", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Petr /Zkušební/", "1 SEX M", "1 FAMC @F1@",
    "0 @I4@ INDI", "1 NAME Eva /Zkušební/", "1 SEX F", "1 FAMC @F1@", "2 PEDI adopted", "1 FAMS @F2@",
    "0 @I5@ INDI", "1 NAME Ivo /Zkušební/", "1 SEX M", "1 FAMC @F2@",
    "0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 CHIL @I3@", "1 CHIL @I4@",
    "0 @F2@ FAM", "1 WIFE @I4@", "1 CHIL @I5@",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "for (const k of ['openLastOnStart', 'recentFiles', 'treeLook', 'treeSettingsOpen']) localStorage.removeItem(k);";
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
const NAMES = ["Eva", "Ivo", "Jan", "Marie", "Petr"];
/** Křestní jména v boxech stromu podle abecedy. */
const names = () =>
  driver.executeScript(
    `
    const boxes = [...document.querySelectorAll(".canvas svg g.node")].map((g) => [...g.querySelectorAll("text")].map((t) => t.textContent).join(" "));
    return arguments[0].filter((n) => boxes.some((b) => b.includes(n))).join(" ");
  `,
    NAMES,
  );
async function shows(expected) {
  let last = "";
  await driver.wait(async () => (last = await names()) === expected, 10000).catch(() => assert.equal(last, expected));
}
const option = By.css("input[data-option='other-children']");
const mode = (m) => click(By.css(`button[data-mode="${m}"]`));

test("strom jde ukázat bez adoptivních dětí a volba platí pro Potomky, Příbuzenstvo i Rodinu", async () => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Vlastni' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Zkušební Jan", "button"), 20000);
  await click(containing("Zkušební Jan", "button"));
  await el(containing("Jan Zkušební", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await mode("descendants");
  await treeLook();
  // výchozí: strom ukazuje všechny děti
  await shows("Eva Ivo Jan Marie Petr");
  assert.equal(await (await el(option)).isSelected(), true);
  await click(option);
  await shows("Jan Marie Petr");
  await mode("relatives");
  await shows("Jan Marie Petr");
  await mode("family");
  await shows("Jan Marie Petr");
  assert.equal(JSON.parse(await driver.executeScript("return localStorage.getItem('treeLook')")).otherChildren, false);
  await click(option);
  await shows("Eva Jan Marie Petr");
  // u předků volba není
  await ancestorsTree();
  await driver.wait(async () => (await driver.findElements(option)).length === 0, 5000);
});
