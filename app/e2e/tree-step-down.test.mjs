// Skok o generaci dolů ve stromu předků: tlačítko u hlavní osoby se jménem dítěte, nabídka
// všech dětí, o generaci víc a cesta zpátky dolů. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, click, clickSvg, containing, driver, el, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-dolu-"));
const ged = path.join(dir, "dolu.ged");
const saved = path.join(dir, "Dolu.atavia");
// Karel a Marie mají Adama a Bohumila, Bohumil s Danou (dcerou Emila) Cyrila, ten Filipa
const person = (n, name, sex, ...links) => [`0 @I${n}@ INDI`, `1 NAME ${name} /Zkušební/`, `1 SEX ${sex}`, ...links.map((l) => `1 ${l}`)];
const family = (n, ...links) => [`0 @F${n}@ FAM`, ...links.map((l) => `1 ${l}`)];
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    ...person(1, "Karel", "M", "FAMS @F1@"),
    ...person(2, "Marie", "F", "FAMS @F1@"),
    ...person(3, "Adam", "M", "FAMC @F1@"),
    ...person(4, "Bohumil", "M", "FAMC @F1@", "FAMS @F2@"),
    ...person(5, "Dana", "F", "FAMC @F3@", "FAMS @F2@"),
    ...person(6, "Emil", "M", "FAMS @F3@"),
    ...person(7, "Cyril", "M", "FAMC @F2@", "FAMS @F4@"),
    ...person(8, "Filip", "M", "FAMC @F4@"),
    ...family(1, "HUSB @I1@", "WIFE @I2@", "CHIL @I3@", "CHIL @I4@"),
    ...family(2, "HUSB @I4@", "WIFE @I5@", "CHIL @I7@"),
    ...family(3, "HUSB @I6@", "CHIL @I5@"),
    ...family(4, "HUSB @I7@", "CHIL @I8@"),
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "for (const k of ['openLastOnStart', 'recentFiles', 'treeLook']) localStorage.removeItem(k);";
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
const NAMES = ["Adam", "Bohumil", "Cyril", "Dana", "Emil", "Filip", "Karel", "Marie"];
/** Hlavní osoba, všichni ve stromu a text tlačítka dolů. */
const state = () =>
  driver.executeScript(
    `const first = (g) => arguments[0].find((n) => g.textContent.includes(n));
     const nodes = [...document.querySelectorAll('.canvas svg g.node')];
     const root = document.querySelector('.canvas svg g.node.root');
     const button = document.querySelector('[data-step-down]');
     return [root && first(root), nodes.map(first).sort().join(' '), button ? button.innerText.replace(/\\s+/g, ' ').trim() : null];`,
    NAMES,
  );
async function shows(...expected) {
  let last;
  await driver
    .wait(async () => JSON.stringify((last = await state())) === JSON.stringify(expected), 10000)
    .catch(() => assert.deepEqual(last, expected));
}
/** Střed boxu hlavní osoby na obrazovce, až se pohled přestane hýbat. */
async function rootAt() {
  let before = "";
  await driver.wait(async () => {
    const now = await driver.executeScript("return document.querySelector('.canvas svg > g').getAttribute('transform')");
    const same = now === before;
    before = now;
    await driver.sleep(150);
    return same;
  }, 5000);
  return driver.executeScript("const b = document.querySelector('.canvas g.node.root rect.box').getBoundingClientRect(); return [b.left + b.width / 2, b.top + b.height / 2]");
}
const go = By.css("[data-step-down] button.go");
const item = (name) => By.xpath(`//button[starts-with(@role,"menuitem")][contains(., ${JSON.stringify(name)})]`);

test("skok dolů na dítě přidá generaci a nabídne cestu zpátky", async () => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Dolu' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Zkušební Karel", "button"), 20000);
  await click(containing("Zkušební Karel", "button"));
  await el(containing("Karel Zkušební", "h1"));
  await click(By.css("[data-view=tree]"));
  await ancestorsTree();

  // víc dětí a žádné nikam nevede: vybírá uživatel
  await shows("Karel", "Karel", "↓ vybrat dítě ▾");
  await click(go);
  await el(item("Adam"));
  await click(item("Bohumil"));
  await shows("Bohumil", "Bohumil Karel Marie", "↓ Cyril Zkušební");

  // jediné dítě rovnou jménem; box dítěte dojede na místo rodiče
  const before = await rootAt();
  await click(go);
  await shows("Cyril", "Bohumil Cyril Dana Emil Karel Marie", "↓ Filip Zkušební");
  const now = await rootAt();
  assert.ok(Math.hypot(now[0] - before[0], now[1] - before[1]) < 40, `dítě není na místě rodiče: ${before} a ${now}`);
  assert.match(await driver.executeScript("return document.querySelector('.stepper .count').innerText"), /2 z 2/);

  // nahoru ke Karlovi: tlačítko teď zná cestu, po které se přišlo, a ostatní děti jsou pod šipkou
  await clickSvg(await el(By.xpath("//*[name()='g'][contains(@class,'node')][contains(., 'Karel')]//*[name()='rect'][contains(@class,'box')]")));
  await click(By.css("[data-tree-from]"));
  await shows("Karel", "Karel", "↓ Bohumil Zkušební ▾");
  // pohled se po překreslení ještě dorovnává, klik do pohybu by šipku minul
  await settled();
  await rootAt();
  await click(By.css("[data-step-down] button.others"));
  await click(item("Adam"));
  // Adam děti nemá, tlačítko se neukáže
  await shows("Adam", "Adam Karel Marie", null);
});
