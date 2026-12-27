// Dva svazky s týmž partnerem (svatba, rozvod a nová svatba téže dvojice): karty obou se
// otevřou ze seznamu i ze stromu a nezablokují karty ostatních. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, click, containing, driver, el, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-remarried-"));
const ged = path.join(dir, "znovu.ged");
const saved = path.join(dir, "Znovu svoji.atavia");

// Boris a Beata mají dva svazky, Karel je dítětem v obou, Lída jen ve druhém.
// Marek je Borisův syn s Danou, takže Karel je jeho nevlastní bratr dvakrát.
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Boris /Dvojitý/", "1 SEX M", "1 FAMS @F1@", "1 FAMS @F2@", "1 FAMS @F3@",
    "0 @I2@ INDI", "1 NAME Beata /Dvojitá/", "1 SEX F", "1 FAMS @F1@", "1 FAMS @F2@",
    "0 @I3@ INDI", "1 NAME Karel /Dvojitý/", "1 SEX M", "1 FAMC @F1@", "1 FAMC @F2@",
    "0 @I4@ INDI", "1 NAME Lída /Dvojitá/", "1 SEX F", "1 FAMC @F2@",
    "0 @I5@ INDI", "1 NAME Dana /Jiná/", "1 SEX F", "1 FAMS @F3@",
    "0 @I6@ INDI", "1 NAME Marek /Dvojitý/", "1 SEX M", "1 FAMC @F3@",
    "0 @I7@ INDI", "1 NAME Adam /Sám/", "1 SEX M",
    "0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 CHIL @I3@", "1 MARR", "2 DATE 3 DEC 1938", "1 DIV", "2 DATE 1940",
    "0 @F2@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 CHIL @I3@", "1 CHIL @I4@", "1 MARR", "2 DATE 11 JUL 1942",
    "0 @F3@ FAM", "1 HUSB @I1@", "1 WIFE @I5@", "1 CHIL @I6@", "1 MARR", "2 DATE 5 MAY 1950",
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

/** Karta osoby ze seznamu; `heading` je jméno v záhlaví karty. */
async function open(listName, heading) {
  await click(By.xpath(`//ul[contains(@class,'people')]//button[contains(@data-name, ${JSON.stringify(listName)})]`));
  await el(containing(heading, "h1"));
}
const count = async (css) => (await driver.findElements(By.css(css))).length;

test("karta osoby se dvěma svazky s týmž partnerem", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Znovu svoji' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Dvojitý Boris", "button"), 20000);

  await open("Boris", "Boris Dvojitý");
  assert.equal(await count("section.unions .union"), 3, "oba svazky s Beatou a svazek s Danou");
  // v mini stromu je každá partnerka jednou, obě se vejdou
  assert.equal(await count("[data-mini='partner']"), 2);
  assert.equal(await count("[data-mini='child']"), 3);
  await open("Beata", "Beata Dvojitá");
  assert.equal(await count("section.unions .union"), 2);
  assert.equal(await count("[data-mini='partner']"), 1);
});

test("karty dětí a ostatních osob jdou otevřít dál", async () => {
  await open("Marek", "Marek Dvojitý");
  const half = await driver.findElements(By.xpath("//section[contains(@class,'parents')]//button[contains(@class,'chip')][contains(., 'Karel')]"));
  assert.equal(half.length, 1, "nevlastní bratr z obou svazků jen jednou");
  await open("Karel", "Karel Dvojitý");
  await open("Lída", "Lída Dvojitá");
  // Karel je Lídin vlastní bratr, Marek nevlastní po otci
  const parents = await (await el(By.css("section.parents"))).getAttribute("textContent");
  assert.match(parents, /sourozenci[^]*Karel[^]*po otci[^]*Marek/i);
  assert.doesNotMatch(parents, /nevlastní sourozenci po matce/i);
  await open("Adam", "Adam Sám");
});

test("strom téže dvojice ve všech směrech", async () => {
  for (const [list, heading] of [["Boris", "Boris Dvojitý"], ["Karel", "Karel Dvojitý"]]) {
    await open(list, heading);
    await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
    for (const mode of ["family", "relatives", "ancestors", "descendants"]) {
      if (mode === "ancestors") await ancestorsTree();
      else await click(By.css(`button[data-mode="${mode}"]`));
      await settled();
      const names = await driver.executeScript("return [...document.querySelectorAll('svg g.node')].map((g) => g.textContent).join('|')");
      assert.ok(names.includes(list), `${heading}, ${mode}: ${names}`);
    }
    await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Karta osoby']"));
    await el(containing(heading, "h1"));
  }
});
