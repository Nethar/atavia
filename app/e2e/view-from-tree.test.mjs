// Upravit rozložení z každého druhu stromu: boxy se nepřekrývají ani s dlouhým textem, komentář
// „otec neznámý“ stojí ve výšce matky a z režimu „Co je doložené“ rozložení udělat nejde.
// Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, assert, By, click, containing, driver, el, editLayout, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-rozlozeni-"));
const ged = path.join(dir, "rozlozeni.ged");
const saved = path.join(dir, "Rozlozeni.atavia");

// Eva je dcera Marie a neznámého otce, Marie dcera Josefa a Anny; Josef i Anna mají rodiče.
const people = [
  ["Eva", "F", 1939, "dělnice", "", [1], [6, 7], true],
  ["Marie", "F", 1911, "", "Horní Zkušebnice čp. 6", [2], [1]],
  ["Josef", "M", 1876, "", "Dolní Zkušebnice 126", [3], [2]],
  ["Anna", "F", 1880, "", "", [4], [2]],
  ["Vojtěch", "M", 1844, "chalupník a obecní starší", "Dolní Zkušebnice 368", [], [3]],
  ["Filoména", "F", 0, "", "", [], [3]],
  ["František", "M", 1848, "chalupník", "Dolní Zkušebnice 293", [], [4]],
  ["Barbora", "F", 0, "", "", [], [4]],
  ["Karel", "M", 1935, "strojník u velmi dlouhé firmy", "Zkušebnice nad Dlouhou řekou 1234", [], [6]],
  ["Ivo", "M", 1960, "", "", [6], []],
  ["Jan", "M", 1962, "učitel", "Horní Zkušebnice čp. 6", [6], []],
  ["Ota", "M", 0, "", "", [], [7]],
  ["Alžběta", "F", 1970, "", "", [7], []],
];
const ged_lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
const fams = new Map();
people.forEach(([given, sex, year, job, home, childOf, partnerIn, unknown], i) => {
  const id = `@I${i + 1}@`;
  ged_lines.push(`0 ${id} INDI`, `1 NAME ${given} /Zkušební/`, `1 SEX ${sex}`);
  if (year) ged_lines.push("1 BIRT", `2 DATE ${year}`);
  if (job) ged_lines.push(`1 OCCU ${job}`);
  if (home) ged_lines.push("1 RESI", `2 PLAC ${home}`);
  if (unknown) ged_lines.push("1 _FATHER_UNKNOWN Y");
  for (const f of childOf) {
    ged_lines.push(`1 FAMC @F${f}@`);
    fams.set(f, [...(fams.get(f) ?? []), `1 CHIL ${id}`]);
  }
  for (const f of partnerIn) {
    ged_lines.push(`1 FAMS @F${f}@`);
    fams.set(f, [`1 ${sex === "M" ? "HUSB" : "WIFE"} ${id}`, ...(fams.get(f) ?? [])]);
  }
});
for (const [f, rows] of fams) ged_lines.push(`0 @F${f}@ FAM`, ...rows);
writeFileSync(ged, [...ged_lines, "0 TRLR"].join("\n") + "\n");

const KEYS = "['openLastOnStart', 'recentFiles', 'treeLook', 'treeSettingsOpen', 'treeBox', 'treeBoxAuto', 'treeBoxWedding']";
const CLEAR = `for (const k of ${KEYS}) localStorage.removeItem(k);`;
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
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

/** Osoby a komentáře zobrazené plochy: jméno a obdélník na obrazovce. */
const shapes = () =>
  driver.executeScript(`
    const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node"));
    return [...svg.querySelectorAll("g.node, g.comment")].map((g) => {
      const r = g.querySelector(g.classList.contains("node") ? "rect.box" : "rect").getBoundingClientRect();
      return { text: [...g.querySelectorAll("text")].map((t) => t.textContent).join(" "), x: r.x, y: r.y, w: r.width, h: r.height };
    });
  `);

/** Rozložení z právě zobrazeného stromu: nic se nepřekrývá a neznámý otec je u matky. */
async function checkLayout(what) {
  await editLayout();
  await el(By.css(".views svg g.comment"));
  await new Promise((r) => setTimeout(r, 1000)); // šířky boxů podle dočtených údajů
  const list = await shapes();
  assert.ok(list.length > 3, what);
  list.forEach((a, i) => {
    for (const b of list.slice(i + 1)) {
      const apart = a.x + a.w <= b.x + 1 || b.x + b.w <= a.x + 1 || a.y + a.h <= b.y + 1 || b.y + b.h <= a.y + 1;
      assert.ok(apart, `${what}: „${a.text}“ a „${b.text}“ se překrývají`);
    }
  });
  const father = list.find((s) => s.text.includes("otec neznámý"));
  const mother = list.find((s) => s.text.includes("Marie"));
  const [dx, dy] = [father.x + father.w / 2 - mother.x - mother.w / 2, father.y + father.h / 2 - mother.y - mother.h / 2];
  assert.ok(Math.min(Math.abs(dx), Math.abs(dy)) < 2, `${what}: čára k matce není rovná (${dx}, ${dy})`);
  // Karel a Eva jsou partneři: vedle sebe, nebo pod sebou, čára mezi nimi není šikmá
  const [karel, eva] = ["Karel", "Eva"].map((n) => list.find((s) => s.text.includes(n)));
  if (karel) {
    const off = Math.min(Math.abs(karel.x + karel.w / 2 - eva.x - eva.w / 2), Math.abs(karel.y - eva.y));
    assert.ok(off < 2, `${what}: čára mezi partnery je šikmá (${off})`);
  }
}

async function openEva(box) {
  await driver.executeScript(
    CLEAR +
      "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Rozlozeni' }])); localStorage.setItem('openLastOnStart', 'true');" +
      "for (const k of ['treeBoxAuto', 'treeBoxWedding']) localStorage.setItem(k, '1'); localStorage.setItem('treeBox', arguments[1]);",
    saved,
    JSON.stringify(box),
  );
  await driver.navigate().refresh();
  await click(containing("Zkušební Eva", "button"), 20000);
  await el(containing("Eva Zkušební", "h1"));
  await click(By.css("[data-view=tree]"));
}

const lines = [{ text: "{jméno} {příjmení}", bold: true }, { text: "* {narození} † {úmrtí}" }, { text: "{povolání}, {bydliště}" }];
for (const auto of [true, false]) {
  test(`Upravit rozložení, šířka boxů ${auto ? "podle textu" : "pevná"}`, async () => {
    if (auto) assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
    await openEva({ lines, auto, photo: "none", wedding: ["{svatba}", "{místo svatby}"] });
    for (const orientation of ["Na výšku", "Na šířku"]) {
      for (const mode of ["ancestors", "relatives", "family", "wide"]) {
        // z rozložení zpět na automatický strom
        await click(By.css(`button[data-mode="${mode === "ancestors" ? "relatives" : mode === "wide" ? "family" : mode}"]`));
        if (mode === "ancestors") await ancestorsTree();
        await treeLook();
        await click(By.xpath(`//aside[contains(@class,'tree-settings')]//button[normalize-space(.)='${orientation}']`));
        const wide = await driver.findElements(By.css("input[data-option='wide-family']"));
        if (wide.length && (await wide[0].isSelected()) !== (mode === "wide")) await wide[0].click();
        await checkLayout(`${mode}, ${orientation}`);
      }
    }
  });
}

test("s „Co je doložené“ upravit rozložení nejde a nabídka řekne proč", async () => {
  await click(By.css('button[data-mode="relatives"]'));
  await ancestorsTree();
  await treeLook();
  await click(By.css("[data-option='evidence']"));
  await click(By.css("button.my-trees"));
  const item = await el(By.xpath('//button[@role="menuitem"][contains(., "Upravit rozložení")]'));
  assert.equal(await item.isEnabled(), false);
  assert.match(await (await el(By.css("[role=menu] .note"))).getText(), /Co je doložené.*Vypněte/s);
  // dřív uložená rozložení jdou otevřít dál
  await click(By.xpath('//button[@role="menuitem"][contains(., "Eva Zkušební, předci")]'));
  await el(By.css(".views svg g.comment"));
});

test("box dítěte se při tažení přichytí pod čáru od rodičů", async () => {
  await new Promise((r) => setTimeout(r, 1000));
  /** Odchylka středu Marie od středu spojnice jejích rodičů a měřítko plochy. */
  const off = async () => {
    const list = await shapes();
    const [josef, anna, marie] = ["Josef", "Anna", "Marie"].map((n) => list.find((s) => s.text.includes(n)));
    return marie.x + marie.w / 2 - (josef.x + josef.w + anna.x) / 2;
  };
  const scale = await driver.executeScript("const r = document.querySelector('.views svg g.node rect.box'); return r.getBoundingClientRect().width / r.width.baseVal.value;");
  const drag = async (to) => {
    const m = (await shapes()).find((s) => s.text.includes("Marie"));
    const [x, y] = [Math.round(m.x + m.w / 2), Math.round(m.y + m.h / 2)];
    const by = Math.round(to - (await off()));
    await driver.actions().move({ x, y }).press().move({ x: x + 15, y: y + 20 }).move({ x: x + by, y: y + 20 }).perform();
  };

  // asi 7 bodů vedle: rovně stojí už během tažení a zůstane tak
  await drag(7 * scale);
  assert.ok(Math.abs(await off()) < 0.6, `při tažení ${await off()}`);
  await driver.actions().release().perform();
  assert.ok(Math.abs(await off()) < 0.6, `po puštění ${await off()}`);
  // dál stranou se nepřichytí
  await drag(40 * scale);
  await driver.actions().release().perform();
  assert.ok((await off()) > 25 * scale, `stranou ${await off()}`);
});
