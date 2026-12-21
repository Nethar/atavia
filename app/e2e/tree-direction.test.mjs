// Směr stromu ve Vzhledu: starší generace vlevo/vpravo (na šířku) nebo nahoře/dole (na výšku),
// každý druh stromu si směr pamatuje zvlášť. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, click, containing, driver, el, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-smer-"));
const ged = path.join(dir, "smer.ged");
const saved = path.join(dir, "Smer.atavia");

writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Jan /Rodový/", "1 SEX M", "1 FAMS @F1@",
    "0 @I2@ INDI", "1 NAME Marie /Rodová/", "1 SEX F", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Petr /Rodový/", "1 SEX M", "1 FAMC @F1@", "1 FAMS @F2@", "1 FAMS @F3@",
    "0 @I4@ INDI", "1 NAME Eva /Rodová/", "1 SEX F", "1 FAMC @F1@",
    "0 @I5@ INDI", "1 NAME Anna /Rodová/", "1 SEX F", "1 FAMS @F2@",
    "0 @I6@ INDI", "1 NAME Klára /Rodová/", "1 SEX F", "1 FAMS @F3@",
    "0 @I7@ INDI", "1 NAME Tomáš /Rodový/", "1 SEX M", "1 FAMC @F2@",
    "0 @I8@ INDI", "1 NAME Emil /Rodový/", "1 SEX M", "1 FAMC @F3@",
    "0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 MARR", "2 DATE 1 MAY 1900", "1 CHIL @I3@", "1 CHIL @I4@",
    "0 @F2@ FAM", "1 HUSB @I3@", "1 WIFE @I5@", "1 CHIL @I7@",
    "0 @F3@ FAM", "1 HUSB @I3@", "1 WIFE @I6@", "1 CHIL @I8@",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles'); localStorage.removeItem('treeLook');";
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

/** Boxy na ploše podle křestního jména: střed vodorovně a horní okraj. */
const boxes = () =>
  driver.executeScript(`
    const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node"));
    const out = {};
    for (const g of svg.querySelectorAll("g.node")) {
      const text = [...g.querySelectorAll("text")].map((t) => t.textContent).join(" ");
      const first = ["Jan", "Marie", "Petr", "Eva", "Anna", "Klára", "Tomáš", "Emil"].find((n) => text.includes(n));
      const m = g.transform.baseVal.consolidate()?.matrix;
      const w = g.querySelector("rect.box").width.baseVal.value;
      if (first) out[first] = { x: Math.round(m.e + w / 2), y: Math.round(m.f) };
    }
    out.badges = svg.querySelectorAll("g.union-badge").length;
    return out;
  `);

test("směr stromu: starší dole nebo vpravo a zpět, volba se pamatuje", async () => {
  await driver.executeScript(CLEAR);
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Smer' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Rodový Petr", "button"), 20000);
  await click(containing("Rodový Petr", "button"));
  await el(containing("Petr Rodový", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="relatives"]'));
  await driver.wait(async () => Object.keys(await boxes()).length >= 5, 10000);

  // výchozí na výšku: rodiče nad Petrem, děti pod ním
  let b = await boxes();
  assert.ok(b.Jan.y < b.Petr.y && b.Tomáš.y > b.Petr.y);

  const direction = async (value) => {
    if (!(await driver.findElements(By.css("select[data-option='direction']"))).length)
      await click(By.xpath("//button[contains(normalize-space(.),'Vzhled')]"));
    const select = await el(By.css("select[data-option='direction']"));
    await driver.executeScript("arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change'))", select, value);
  };
  await direction("last");
  await driver.wait(async () => { const x = await boxes(); return x.Jan.y > x.Petr.y; }, 5000, "krok 1");
  b = await boxes();
  assert.ok(b.Tomáš.y < b.Petr.y, "děti jsou nad osobou");

  // na šířku má příbuzenstvo svůj výchozí směr (starší vlevo), volba se pak nastaví zvlášť
  await click(By.xpath("//button[normalize-space(.)='Na šířku']"));
  await driver.wait(async () => { const x = await boxes(); return x.Jan.x < x.Petr.x; }, 5000, "krok 2");
  await direction("last");
  await driver.wait(async () => { const x = await boxes(); return x.Jan.x > x.Petr.x; }, 5000, "krok 3");
  b = await boxes();
  assert.ok(b.Tomáš.x < b.Petr.x);
  await direction("first");
  await driver.wait(async () => { const x = await boxes(); return x.Jan.x < x.Petr.x; }, 5000, "krok 4");
  const savedOlder = () => driver.executeScript("return JSON.parse(localStorage.getItem('treeLook')).olderBy");
  assert.deepEqual(await savedOlder(), { "relatives|vertical": "last", "relatives|horizontal": "first" });

  // jiný druh stromu má svůj výchozí směr: vývod na šířku má předky vpravo
  await ancestorsTree();
  await driver.wait(async () => { const x = await boxes(); return x.Jan && x.Jan.x > x.Petr.x; }, 5000, "krok 5");
  assert.equal(await driver.executeScript("return document.querySelector(\"select[data-option='direction']\")?.value ?? null") ?? "last", "last");
  await click(By.css('button[data-mode="relatives"]'));
  await driver.wait(async () => { const x = await boxes(); return x.Jan.x < x.Petr.x; }, 5000, "krok 6");
  const vertical = By.xpath("//button[normalize-space(.)='Na výšku']");
  if (!(await driver.findElements(vertical)).length) await click(By.xpath("//button[contains(normalize-space(.),'Vzhled')]"));
  await click(vertical);
});
