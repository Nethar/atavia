// Zvýraznění přímých předků domovské osoby a dětí zemřelých v útlém věku:
// volby v Nastavení › Karta osoby (výchozí vypnuté), karta osoby a strom. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, settingsField, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-marks-"));
const ged = path.join(dir, "predci.ged");
const saved = path.join(dir, "Předci.atavia");

writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Petr /Předek/", "1 SEX M", "1 BIRT", "2 DATE 1 JAN 1950", "1 FAMC @F1@",
    "0 @I2@ INDI", "1 NAME Jan /Předek/", "1 SEX M", "1 BIRT", "2 DATE 1 JAN 1920", "1 FAMS @F1@", "1 FAMC @F2@",
    "0 @I3@ INDI", "1 NAME Marie /Předková/", "1 SEX F", "1 FAMS @F1@",
    "0 @I4@ INDI", "1 NAME Karel /Předek/", "1 SEX M", "1 FAMS @F2@",
    "0 @I5@ INDI", "1 NAME Anna /Předková/", "1 SEX F", "1 BIRT", "2 DATE 3 APR 1952", "1 DEAT", "2 DATE 10 MAY 1952", "1 FAMC @F1@",
    "0 @I6@ INDI", "1 NAME Josef /Předek/", "1 SEX M", "1 FAMC @F2@",
    "0 @F1@ FAM", "1 HUSB @I2@", "1 WIFE @I3@", "1 CHIL @I1@", "1 CHIL @I5@",
    "0 @F2@ FAM", "1 HUSB @I4@", "1 CHIL @I2@", "1 CHIL @I6@",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR =
  "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles'); localStorage.removeItem('lineageMarks'); localStorage.removeItem('treeLook'); localStorage.removeItem('treeBox');";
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

const listItem = (name) => By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.), ${JSON.stringify(name)})]`);
const ancestorFlag = By.css("section.person [data-mark='ancestor']");

async function card(listName, heading) {
  await click(listItem(listName));
  await el(containing(heading, "h1"));
}

/** Boxy ve stromu: křestní jméno → zvýraznění (třída rámečku). */
const boxes = () =>
  driver.executeScript(`
    const out = {};
    for (const g of document.querySelectorAll("svg g.node")) {
      const text = [...g.querySelectorAll("text")].map((t) => t.textContent).join(" ");
      const first = ["Petr", "Jan", "Marie", "Karel", "Anna", "Josef"].find((n) => text.includes(n));
      const box = g.querySelector("rect.box");
      if (first && box) out[first] = ["ancestor", "young"].filter((c) => box.classList.contains(c)).join(" ");
    }
    return out;
  `);

/** Strom jako obrázek (stejná cesta jako tisk a export): PNG v base64. */
async function printed() {
  await driver.executeScript(`window.__png = null;
    navigator.clipboard.write = async (items) => {
      const bytes = new Uint8Array(await (await items[0].getType("image/png")).arrayBuffer());
      window.__png = btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""));
    };
    const svg = document.querySelector(".canvas > svg"), r = svg.getBoundingClientRect();
    svg.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: r.left + 8, clientY: r.top + 8 }));`);
  await click(byText("Kopírovat celý strom", "button"));
  const png = await driver.wait(() => driver.executeScript("return window.__png"), 10000, "obrázek se nevytvořil");
  return png;
}

test("přímí předci domovské osoby a zemřelé děti: vypnuto, zapnutí v Nastavení, karta a strom", async () => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Předci' }])); localStorage.setItem('openLastOnStart', 'true');" +
      // strom příbuzenstva bez ohledu na to, co nechal předchozí test
      "localStorage.setItem('treeLook', JSON.stringify({ mode: 'relatives' }));",
    saved,
  );
  await driver.navigate().refresh();
  await el(listItem("Předek Petr"), 20000);

  await driver.actions().contextClick(await el(listItem("Předek Petr"))).perform();
  await click(By.xpath("//div[@role='menu']/button[normalize-space(.)='Nastavit jako domovskou osobu']"));

  // výchozí stav: nic se nezvýrazňuje
  await card("Předek Jan", "Jan Předek");
  await el(containing("Anna Předková", "button"));
  assert.equal((await driver.findElements(ancestorFlag)).length, 0);
  assert.equal((await driver.findElements(By.css("[data-mark='young']"))).length, 0);

  // zapnutí v Nastavení › Karta osoby
  await click(By.css("button[title='Nastavení']"));
  await el(By.css("[aria-modal]"));
  await (await settingsField("marks-ancestors")).click();
  await (await settingsField("marks-young")).click();
  assert.equal(await (await settingsField("marks-young-age")).getAttribute("value"), "15");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  assert.deepEqual(JSON.parse(await driver.executeScript("return localStorage.getItem('lineageMarks')")), {
    ancestors: true,
    young: true,
    youngAge: 15,
  });

  // karta předka: štítek a věk zemřelé dcery
  await el(ancestorFlag);
  assert.equal(await (await el(ancestorFlag)).getText(), "přímý předek");
  const anna = await el(By.xpath("//button[contains(@class,'chip')][.//span[@data-mark='young']]"));
  assert.match(await anna.getText(), /Anna Předková \(1 měsíc\)/);

  // strýc ani domovská osoba sama přímým předkem nejsou
  await card("Předek Josef", "Josef Předek");
  assert.equal((await driver.findElements(ancestorFlag)).length, 0);
  await card("Předek Petr", "Petr Předek");
  assert.equal((await driver.findElements(ancestorFlag)).length, 0);
  await card("Předková Anna", "Anna Předková");
  assert.equal(await (await el(By.css("section.person [data-mark='young']"))).getText(), "zemřela ve věku 1 měsíc");

  // seznam osob: značka ▲ u přímých předků a vysvětlivka
  const marked = await driver.executeScript(
    "return [...document.querySelectorAll('ul.people button')].filter((b) => b.querySelector(\"[data-mark='ancestor']\")).map((b) => b.dataset.name)",
  );
  assert.deepEqual(marked.sort(), ["Předek Jan", "Předek Karel", "Předková Marie"].sort());
  await el(By.css("[data-legend='ancestor']"));

  // strom: předci bez zvýraznění, zemřelé dítě až po zapnutí v Nastavení
  await card("Předek Petr", "Petr Předek");
  await click(By.css("[data-view=tree]"));
  await driver.wait(async () => (await boxes()).Karel !== undefined, 10000);
  let b = await boxes();
  assert.deepEqual([b.Karel, b.Jan, b.Anna], ["", "", ""]);
  await treeLook();
  await click(By.css("[data-option='panel-young-dead']"));
  await driver.wait(async () => (await boxes()).Anna === "young", 10000);
  b = await boxes();
  assert.deepEqual([b.Karel, b.Jan, b.Petr], ["", "", ""]);
  assert.equal(JSON.parse(await driver.executeScript("return localStorage.getItem('treeBox')")).youngDead, 15);

  // předci domovské osoby mají ve stromu vlastní volbu, nezávislou na volbě pro kartu
  const plain = await printed();
  await click(By.css("[data-option='panel-home-ancestors']"));
  await driver.wait(async () => (await boxes()).Karel === "ancestor", 10000);
  b = await boxes();
  assert.deepEqual([b.Jan, b.Marie, b.Petr, b.Anna], ["ancestor", "ancestor", "", "young"]);
  assert.equal(JSON.parse(await driver.executeScript("return localStorage.getItem('treeBox')")).homeAncestors, true);
  assert.equal((await driver.findElements(By.css("[data-note='no-home']"))).length, 0);
  assert.ok((await printed()) !== plain, "zvýraznění je i v tisku a obrázcích");
  await click(By.css("button[title='Nastavení']"));
  await el(By.css("[aria-modal]"));
  await (await settingsField("marks-ancestors")).click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await gone(By.css("[data-legend='ancestor']"));
  assert.equal((await boxes()).Karel, "ancestor", "vypnutí na kartě strom nemění");

  // bez domovské osoby není koho zvýraznit a panel řekne proč
  await driver.actions().contextClick(await el(listItem("Předek Petr"))).perform();
  await click(By.xpath("//div[@role='menu']/button[normalize-space(.)='Zrušit domovskou osobu']"));
  await el(By.css("[data-note='no-home']"));
  await driver.wait(async () => (await boxes()).Karel === "", 10000);
  await driver.executeScript("localStorage.removeItem('treeBox')");
});
