// Co je doložené: strom Předci obarví narození, svatbu a úmrtí podle toho, jestli je u nich zápis.
// Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, byText, click, clickSvg, containing, driver, el, gone, treeLook, useApp } from "./helpers.mjs";
import { button, fact, inTop, pickSource, saveRecord } from "./records.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-evidence-"));
const ged = path.join(dir, "dolozene.ged");
const saved = path.join(dir, "Dolozene.atavia");
writeFileSync(
  ged,
  `0 HEAD
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
0 @I1@ INDI
1 NAME Cyril /Zkušební/
1 SEX M
1 BIRT
2 DATE 2 FEB 2001
1 FAMC @F1@
0 @I2@ INDI
1 NAME Adam /Zkušební/
1 SEX M
1 BIRT
2 DATE 1 JAN 1960
2 PLAC Lhota, okres Zkušebnice
2 SOUR @S1@
3 PAGE fol. 7
1 RESI
2 PLAC Dolní Ves, okres Zkušebnice
1 OCCU mlynář
1 DEAT
2 DATE 2010
1 FAMS @F1@
0 @I3@ INDI
1 NAME Berta /Zkušební/
1 SEX F
1 DEAT Y
1 FAMS @F1@
0 @F1@ FAM
1 HUSB @I2@
1 WIFE @I3@
1 CHIL @I1@
1 MARR
2 DATE 1 FEB 1990
0 @S1@ SOUR
1 TITL Zkušební matrika
0 TRLR
`,
);

after(async () => {
  await driver
    ?.executeScript("for (const k of ['openLastOnStart', 'recentFiles', 'treeLook', 'treeSettingsOpen', 'print']) localStorage.removeItem(k)")
    .catch(() => {});
  // Windows nedovolí smazat soubor, který má program otevřený
  await driver?.executeAsyncScript("const done = arguments[0]; window.__TAURI_INTERNALS__.invoke('close_tree', {}).then(done, done)").catch(() => {});
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

/** Řádky ve stromu: „record N 1.1.1960 Lhota“, seřazené. */
const rows = () =>
  driver.executeScript(
    "return [...document.querySelectorAll('svg g.fact')].map((g) => [g.classList[1], ...[...g.querySelectorAll('text')].map((t) => t.textContent)].join(' ')).sort()",
  );
async function waitRows(want) {
  try {
    await driver.wait(async () => JSON.stringify(await rows()) === JSON.stringify([...want].sort()), 10000);
  } catch {
    assert.deepEqual(await rows(), [...want].sort());
  }
}
const row = (text) => By.xpath(`//*[local-name()='g'][@data-fact][.//*[local-name()='text'][contains(.,'${text}')]]/*[local-name()='rect']`);
/** Řádek má přes podklad text, klik jde proto na jeho místo. */
const clickRow = async (text) => clickSvg(await el(row(text)));
const boxOf = (name) => By.xpath(`//*[local-name()='g'][contains(@class,'node')]//*[local-name()='text'][contains(.,'${name}')]`);
const marked = (name) => driver.executeScript("return !!document.querySelector('svg g.node.selected')?.textContent.includes(arguments[0])", name);
/** Okno Svazek: přepíše datum svatby a zavře ho. */
async function editWedding(from, to) {
  await inTop(byText("Svazek", "h2"));
  const input = await driver.wait(async () => {
    for (const i of await driver.findElements(By.css(".event input"))) if ((await i.getAttribute("value")) === from) return i;
    return null;
  }, 5000);
  await input.clear();
  await input.sendKeys(to);
  assert.equal(await input.getAttribute("value"), to);
  await (await inTop(button("Zavřít"))).click();
  await gone(byText("Svazek", "h2"));
}

useApp();

test("strom předků ukáže, co je doložené, a klik otevře nebo přidá zápis", async () => {
  await driver.executeScript("localStorage.removeItem('treeLook')");
  const failed = await driver.executeAsyncScript(
    "const done = arguments[2]; window.__TAURI_INTERNALS__.invoke('gedcom_import', { path: arguments[0], options: {}, saveTo: arguments[1] }).then(() => done(null), (e) => done(String(e?.message ?? e)))",
    ged,
    saved,
  );
  assert.equal(failed, null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Dolozene' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Zkušební Cyril", "button"), 20000);
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Cyril')]"));
  await el(containing("Cyril", "h1"));
  await click(byText("Strom", "button"));
  await ancestorsTree();
  await el(By.css("svg g.node"));
  assert.deepEqual(await rows(), []);
  await treeLook();
  await click(By.css("[data-option=evidence]"));
  await waitRows(["known N 2.2.2001", "plain žije", "record N 1.1.1960 Lhota", "known Z 2010", "unknown N nevíme", "unknown Z nevíme", "known O 1.2.1990"]);
  await el(By.css("[data-evidence-legend]"));

  // klik na N otevře všechny události osoby podle života, rozbalené u narození; zápis je hned v něm
  const summary = (kind) => By.xpath(`//*[@data-events-window]//button[contains(@class,'summary')][.//span[contains(@class,'kind')][.='${kind}']]`);
  const eventKinds = () => driver.executeScript("return [...document.querySelectorAll('[data-events-window] .event .kind')].map((k) => k.textContent.trim())");
  const closeEvents = async () => {
    await (await inTop(button("Zavřít"))).click();
    await gone(By.css("[data-events-window]"));
  };
  await clickRow("1.1.1960");
  await inTop(byText("Události: Adam Zkušební", "h2"));
  // křest je u rozbaleného narození připravený
  assert.deepEqual(await eventKinds(), ["Narození", "Křest", "Úmrtí"]);
  await inTop(summary("Úmrtí"));
  await inTop(By.xpath("//*[@data-events-window]//*[contains(@class,'record')]//*[.='Zkušební matrika']"));

  await closeEvents();

  // žlutý: nový zápis se přidá v okně a po zavření řádek zezelená
  await clickRow("2.2.2001");
  await (await inTop(By.xpath("//*[@data-events-window]//button[.='+ Pramen']"))).click();
  await inTop(By.css("[data-source-picker]"));
  assert.equal(await (await fact("2.2.2001")).isSelected(), true);
  await pickSource("Zkušební matrika");
  await saveRecord();
  await closeEvents();
  await waitRows(["record N 2.2.2001", "plain žije", "record N 1.1.1960 Lhota", "known Z 2010", "unknown N nevíme", "unknown Z nevíme", "known O 1.2.1990"]);

  // svatba otevře okno svazku toho páru a změna se hned ukáže ve stromu
  await clickRow("1.2.1990");
  await editWedding("1.2.1990", "3.2.1990");
  await waitRows(["record N 2.2.2001", "plain žije", "record N 1.1.1960 Lhota", "known Z 2010", "unknown N nevíme", "unknown Z nevíme", "known O 3.2.1990"]);

  // „Strom odsud“ u označeného předka nezakryje řádek svatby, na výšku ani na šířku
  for (const [layout, name] of [["Na výšku", "Adam"], ["Na šířku", "Adam"], ["Na šířku", "Berta"], ["Na výšku", "Berta"]]) {
    await click(byText(layout, "button"));
    await driver.wait(async () => {
      await clickSvg(await el(boxOf(name)));
      return marked(name);
    }, 10000);
    await el(By.css("[data-tree-from]"));
    await driver.wait(
      () =>
        driver.executeScript(`
          const b = document.querySelector('[data-tree-from]').getBoundingClientRect();
          const o = document.querySelector("svg g.fact[data-fact^='O'] rect").getBoundingClientRect();
          return b.bottom <= o.top || b.top >= o.bottom || b.right <= o.left || b.left >= o.right;`),
      5000,
      `tlačítko zakrývá svatbu: ${layout}, ${name}`,
    );
  }

  // klik do prázdné plochy označení zruší, tažení ne
  const { x, y } = await driver.executeScript(
    "const s = document.querySelector('.canvas svg').getBoundingClientRect(); return { x: Math.round(s.left + 30), y: Math.round(s.top + s.height / 2) };",
  );
  await driver.actions().move({ x, y }).press().move({ x: x + 40, y }).release().perform();
  assert.equal(await marked("Berta"), true);
  await driver.actions().move({ x, y }).click().perform();
  await driver.wait(() => marked("Cyril"), 5000);
  await gone(By.css("[data-tree-from]"));

  // na šířku je řádek svatby mezi rodiči
  await click(byText("Na šířku", "button"));
  const between = await driver.wait(
    () =>
      driver.executeScript(`
        const box = (n) => [...document.querySelectorAll('svg g.node')].find((g) => g.textContent.includes(n)).querySelector('rect.box').getBoundingClientRect();
        const o = document.querySelector("svg g.fact[data-fact^='O'] rect").getBoundingClientRect();
        return o.top >= box('Adam').bottom && o.bottom <= box('Berta').top;`),
    10000,
  );
  assert.equal(between, true);
  await click(byText("Na výšku", "button"));

  // šedý otevře tytéž události; zavřené bez vyplnění nic nezaloží, vyplněný údaj se hned ukáže
  await clickRow("nevíme");
  await inTop(byText("Události: Berta Zkušební", "h2"));
  // křest je u rozbaleného narození připravený
  assert.deepEqual(await eventKinds(), ["Narození", "Křest", "Úmrtí"]);
  await closeEvents();
  assert.equal((await rows()).filter((r) => r.endsWith("nevíme")).length, 2);
  await clickRow("nevíme");
  await (await inTop(By.css("[data-events-window] .event:not(.summary) .row input"))).sendKeys("5.5.1962");
  await closeEvents();
  await driver.wait(async () => (await rows()).some((r) => r.endsWith("5.5.1962")), 10000);

  // bydliště a povolání: řádek navíc jen u toho, kdo ho má vyplněný, všechny boxy stejně vysoké
  const boxHeights = () => driver.executeScript("return [...new Set([...document.querySelectorAll('svg g.node rect.box')].map((r) => +r.getAttribute('height')))]");
  const [low] = await boxHeights();
  await click(By.css("[data-option=evidence-residence]"));
  await click(By.css("[data-option=evidence-occupation]"));
  const extra = () => driver.executeScript("return [...document.querySelectorAll('svg g.fact.plain')].map((g) => g.querySelector('text').textContent + '|' + (g.querySelector('title')?.textContent ?? '')).filter((s) => !s.startsWith('žije'))");
  await driver.wait(async () => (await extra()).length === 2, 10000);
  assert.deepEqual(await extra(), ["Dolní Ves|bydliště: Dolní Ves, okres Zkušebnice", "mlynář|povolání: mlynář"]);
  assert.deepEqual(await boxHeights(), [low + 34]);
  assert.equal(await driver.executeScript("return [...document.querySelectorAll('svg g.fact.plain text')].every((t) => t.getBoundingClientRect().width > 0)"), true);
  assert.match(await (await el(By.css("[data-evidence-legend]"))).getText(), /bydliště[^]*povolání/);
  await click(By.css("[data-option=evidence-residence]"));
  await click(By.css("[data-option=evidence-occupation]"));
  await driver.wait(async () => (await boxHeights())[0] === low, 10000);

  // neověřený otec má podbarvené jméno a legenda to vysvětlí, jen dokud ve stromu někdo takový je
  const unsure = () =>
    driver.executeScript(`return {
      names: [...document.querySelectorAll('svg g.node')].filter((g) => g.querySelector('.name-mark')).map((g) => g.querySelector('title').textContent.split('\\n')[0]),
      legend: document.querySelector('[data-legend-unverified]')?.textContent ?? null,
    }`);
  const boxes = () => driver.executeScript("return [...document.querySelectorAll('svg g.node rect.box')].map((r) => r.getAttribute('width') + 'x' + r.getAttribute('height'))");
  const toggleUnsure = async () => {
    await click(byText("Karta osoby", "button"));
    await click(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Cyril')]"));
    await el(containing("Cyril", "h1"));
    await driver.executeScript(
      "const r = arguments[0].getBoundingClientRect(); arguments[0].dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 }));",
      await el(By.xpath("//section[contains(@class,'parents')]//button[contains(@class,'chip')][contains(.,'Adam')]")),
    );
    await click(By.xpath("//div[@role='menu']/button[normalize-space(.)='Neověřeno']"));
    await click(byText("Strom", "button"));
    await el(By.css("[data-evidence-legend]"));
  };
  assert.deepEqual(await unsure(), { names: [], legend: null });
  const sizes = await boxes();
  await toggleUnsure();
  await driver.wait(async () => (await unsure()).legend !== null, 10000);
  assert.deepEqual(await unsure(), { names: ["Adam Zkušební (neověřený otec)"], legend: "Jménoneověřený rodič" });
  assert.deepEqual(await boxes(), sizes);
  if (process.env.SHOT) writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");
  await toggleUnsure();
  await driver.wait(async () => (await unsure()).legend === null, 10000);
  assert.deepEqual((await unsure()).names, []);

  // vypnutím zmizí řádky i legenda
  await click(By.css("[data-option=evidence]"));
  await waitRows([]);
  await gone(By.css("[data-evidence-legend]"));

  // i v běžném stromu popisek svatby otevře okno svazku
  await clickSvg(await el(By.css("svg g.wedding text")));
  await editWedding("3.2.1990", "4.2.1990");
  await el(By.xpath("//*[local-name()='g'][contains(@class,'wedding')]/*[local-name()='text'][contains(.,'1990')]"));
});
