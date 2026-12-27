// Změna rodičů jen jedné osobě, nebo i sourozencům: program se zeptá, komu se úprava
// týká (rodiče jsou společná rodina sourozenců). Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-scope-"));
const ged = path.join(dir, "sestry.ged");
const saved = path.join(dir, "Sestry.atavia");

writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Jan /Tajmar/", "1 SEX M", "1 FAMS @F1@",
    "0 @I2@ INDI", "1 NAME Anna /Tajmarová/", "1 SEX F", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Helena /Tajmarová/", "1 SEX F", "1 FAMC @F1@",
    "0 @I4@ INDI", "1 NAME Kateřina /Tajmarová/", "1 SEX F", "1 FAMC @F1@",
    "0 @I5@ INDI", "1 NAME Marie /Hronková/", "1 SEX F", "1 FAMS @F2@",
    "0 @I6@ INDI", "1 NAME Eva /Hronková/", "1 SEX F", "1 FAMC @F2@",
    "0 @I7@ INDI", "1 NAME Olga /Hronková/", "1 SEX F", "1 FAMC @F2@",
    "0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 CHIL @I3@", "1 CHIL @I4@",
    "0 @F2@ FAM", "1 WIFE @I5@", "1 CHIL @I6@", "1 CHIL @I7@",
    "0 TRLR",
  ].join("\n") + "\n",
);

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

/** Karta osoby ze seznamu. */
async function open(name) {
  await click(By.xpath(`//ul[contains(@class,'people')]//button[contains(@data-name, ${JSON.stringify(name)})]`));
  await el(containing(name, "h1"));
}
/** Otec na kartě otevřené osoby (null, když chybí). */
const father = async () => {
  // karta se po uložení překresluje, takže nalezený prvek může zaniknout dřív, než se přečte
  for (let attempt = 0; ; attempt++) {
    try {
      const chips = await driver.findElements(By.css("section.parents button.chip.Male"));
      return chips.length ? (await chips[0].getAttribute("textContent")).trim() : null;
    } catch (e) {
      if (e?.name !== "StaleElementReferenceError" || attempt >= 5) throw e;
    }
  }
};
/** Počká, až karta ukáže otce `name` (null = žádného). Úprava čeká na zápis na disk, a ten na
 *  Windows, kde zároveň běží záloha po otevření, trvá i několik vteřin. */
async function fatherIs(name, step) {
  let now;
  await driver
    .wait(async () => ((now = await father()), name === null ? now === null : (now ?? "").includes(name)), 20000)
    .catch(() => assert.fail(`${step}: otec má být ${name}, je ${now}`));
}
/** ✕ u otce: tlačítko se ukáže až po najetí myší na kartičku. */
async function unlinkFather() {
  const wrap = await el(By.xpath("//section[contains(@class,'parents')]//span[contains(@class,'wrap')][.//button[contains(@class,'chip') and contains(@class,'Male')]]"));
  await driver.actions().move({ x: 1, y: 1 }).move({ origin: wrap }).perform();
  await click(By.css("section.parents button.remove[title^='Odpojit otce']"));
}
/** „+ Přidat otce“ s novou osobou (otázka se případně zodpoví zvlášť). */
async function addFather(name) {
  await click(byText("+ Přidat otce", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(name);
  await (await inModal(byText("Přidat", "button"))).click();
}
/** Volba v otázce „komu se změna týká“. */
async function choose(label) {
  await el(By.css("button[data-scope]"));
  await click(By.xpath(`//*[@aria-modal]//button[@data-scope][contains(., ${JSON.stringify(label)})]`));
  await gone(By.css("button[data-scope]"));
}

test("otec jen jedné sestře, nebo oběma", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Sestry' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Tajmarová Helena", "button"), 20000);

  // ✕ u otce Heleny: Zrušit v otázce nic nezmění
  await open("Helena");
  await unlinkFather();
  await el(By.css("button[data-scope]"));
  await (await inModal(By.xpath(".//button[normalize-space(.)='Zrušit']"))).click();
  await gone(By.css("button[data-scope]"));
  assert.match((await father()) ?? "", /Jan Tajmar/);
  // … a „Jen osobě Helena“ odebere otce jen jí
  await unlinkFather();
  await choose("Jen osobě Helena");
  await fatherIs(null, "Helena bez otce");
  await open("Kateřina");
  assert.match((await father()) ?? "", /Jan Tajmar/);

  // Helena má teď vlastní rodinu jen s matkou: nový otec se týká jen jí, bez otázky
  await open("Helena");
  await addFather("Josef");
  await fatherIs("Josef", "Helena s novým otcem");
  assert.equal((await driver.findElements(By.css("button[data-scope]"))).length, 0);
  await open("Kateřina");
  assert.match((await father()) ?? "", /Jan Tajmar/);

  // sestry bez otce: nový otec jen Evě, Olga zůstane bez otce
  await open("Eva");
  await addFather("Karel");
  await choose("Jen osobě Eva");
  await gone(By.css("[aria-modal]"));
  await fatherIs("Karel", "Eva s novým otcem");
  await open("Olga");
  assert.equal(await father(), null);

  // ✕ u otce Kateřiny: Kateřina je teď jediné dítě rodiny, otázka nebude
  await open("Kateřina");
  await unlinkFather();
  await fatherIs(null, "Kateřina bez otce");
  assert.equal((await driver.findElements(By.css("button[data-scope]"))).length, 0);

  assert.equal(await invoke("close_tree", {}), null);
});
