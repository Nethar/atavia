// Písmo stromu (⚙ Nastavení › Písmo): platí pro celý strom na obrazovce i v obrázku,
// boxy jsou široké podle něj a strom v Moje stromy může mít jiné. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, driver, editLayout, el, gone, inModal, settled, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-font-"));
const ged = path.join(dir, "pismo.ged");
const saved = path.join(dir, "Písmo.atavia");
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Bořivoj /Šťastný/", "1 SEX M", "1 BIRT", "2 DATE 12 MAR 1885", "2 PLAC Žďár nad Sázavou", "1 FAMS @F1@",
    "0 @I2@ INDI", "1 NAME Růžena /Dvořáčková/", "1 SEX F", "1 BIRT", "2 DATE 8 SEP 1890", "2 PLAC Úštěk", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Bartoloměj Maxmilián /Šťastný/", "1 SEX M", "1 BIRT", "2 DATE 5 APR 1912", "2 PLAC Třešť", "1 FAMC @F1@",
    "0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 CHIL @I3@", "1 MARR", "2 DATE 1 MAY 1910",
    "0 TRLR",
  ].join("\n") + "\n",
);
const CLEAR = "for (const k of ['openLastOnStart', 'recentFiles', 'treeLook', 'treeBox']) localStorage.removeItem(k);";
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
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

/** Vybere písmo na záložce Vzhled otevřeného okna upraveného stromu; náhled je hned v něm. */
async function pick(font) {
  await click(By.id("box-tab-look"));
  await driver.executeScript(
    "const s = document.querySelector(\"[aria-modal] [data-option='font']\"); s.value = arguments[0]; s.dispatchEvent(new Event('change', { bubbles: true }));",
    font,
  );
  const preview = await driver.executeScript("return getComputedStyle(document.querySelector('[aria-modal] .preview svg text')).fontFamily");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  return preview;
}

/** Písma textů ve stromu, načtená písma a boxy, ze kterých text přečnívá nebo v nich je moc místa. */
const look = () =>
  driver.executeScript(`
    const boxes = [...document.querySelectorAll(".canvas svg g.node, svg[data-ready] g.node")].map((g) => {
      const w = g.querySelector("rect.box").getBBox().width;
      const text = Math.max(...[...g.querySelectorAll("text")].map((t) => t.getBBox().x + t.getComputedTextLength()));
      return { w, room: w - text };
    });
    const texts = [...document.querySelectorAll("g.node text, text.label")];
    return { fonts: [...new Set(texts.map((t) => getComputedStyle(t).fontFamily.split(",")[0].replace(/["']/g, "")))], boxes, loaded: [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family.replace(/["']/g, "")) };
  `);
async function drawn(family) {
  await driver.wait(async () => (await look()).loaded.includes(family), 5000, `písmo ${family} se nenačetlo`);
  await settled();
  const l = await look();
  assert.deepEqual(l.fonts, [family]);
  for (const b of l.boxes) assert.ok(b.room >= 5 && b.room < 30, `${family}: ${JSON.stringify(b)}`);
  return l;
}

/** Zkopíruje strom jako obrázek a vrátí ho (PNG v base64). */
async function printed() {
  await driver.executeScript(`const svg = document.querySelector(".canvas > svg, svg[data-ready]"), r = svg.getBoundingClientRect();
    svg.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: r.left + 8, clientY: r.top + 8 }));`);
  await click(byText("Kopírovat celý strom", "button"));
  return driver.wait(() => driver.executeScript("return window.__png"), 10000, "obrázek se nevytvořil");
}

test("písmo stromu: obrazovka, šířka boxů, obrázek a vlastní písmo v Moje stromy", async () => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Písmo' }])); localStorage.setItem('openLastOnStart', 'true');" +
      "localStorage.setItem('treeLook', JSON.stringify({ mode: 'relatives' }));" +
      "localStorage.setItem('treeBox', JSON.stringify({ lines: [{ text: '{jméno} {příjmení}', bold: true }, { text: '* {narození} {místo narození}' }], auto: true, photo: 'color', wedding: ['⚭ {svatba}'] })); localStorage.setItem('treeBoxAuto', '1'); localStorage.setItem('treeBoxWedding', '1');",
    saved,
  );
  await driver.navigate().refresh();
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(normalize-space(.), 'Bartoloměj')]"), 20000);
  await click(By.css("[data-view=tree]"));
  await el(By.css(".canvas > svg .node"));
  await settled();
  // výchozí: žádné z písem na výběr se ani nenačte
  assert.ok(!(await look()).loaded.some((f) => f.startsWith("Atavia")));
  const plain = await driver.executeScript("return document.querySelector('.canvas > svg').getAttribute('style')");
  assert.ok(!plain, plain);

  // obrázek pro schránku si test nechá ukázat
  await driver.executeScript(`navigator.clipboard.write = async (items) => {
    const bytes = new Uint8Array(await (await items[0].getType("image/png")).arrayBuffer());
    window.__png = btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""));
  };`);
  const images = new Set();
  for (const [font, family] of [["serif", "Atavia Serif"], ["classic", "Atavia Garamond"], ["typewriter", "Atavia Typewriter"], ["narrow", "Atavia Narrow"], ["script", "Atavia Script"]]) {
    await treeLook();
    await driver.executeScript(
      "arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change', { bubbles: true }))",
      await el(By.css("aside.tree-settings [data-option='font']")),
      font,
    );
    await drawn(family);
    assert.equal(JSON.parse(await driver.executeScript("return localStorage.getItem('treeBox')")).font, font);
    await driver.executeScript("window.__png = null");
    images.add(await printed());
  }
  assert.equal(images.size, 5, "každé písmo dá jiný obrázek");

  // upravený strom dostane písmo výchozího vzhledu a pak má vlastní
  await editLayout();
  await el(By.css("svg[data-ready]"));
  await drawn("Atavia Script");
  await click(By.xpath("//button[normalize-space(.)='Vzhled…']"));
  assert.match(await pick("serif"), /Atavia Serif/);
  await drawn("Atavia Serif");
  assert.equal(JSON.parse(await driver.executeScript("return localStorage.getItem('treeBox')")).font, "script");
  await click(byText("Hotovo", "button"));
  await el(By.css(".canvas > svg .node"));
  await drawn("Atavia Script");
});
