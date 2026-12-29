// Osoba se třemi svazky, z toho jeden bez zapsaného partnera: děti 1. svazku sahají až pod další
// partnery, takže čáry k dětem vedou pod sebou. Každá musí mít svou výšku a popisek svatby
// nesmí ležet přes ně. Strom na výšku i na šířku, uložené rozložení. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, containing, driver, editLayout, el, settled, treeLook, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-union-lines-"));
const ged = path.join(dir, "cary.ged");
const saved = path.join(dir, "Čáry svazků.atavia");

const people = [
  [1, "Karel", "Čárový", "M"],
  [2, "Růžena", "Prvá", "F"],
  [3, "Božena", "Třetí", "F"],
  [4, "Emilie", "Čárová", "F"],
  [5, "Otakar", "Čárový", "M"],
  [6, "Ludmila", "Čárová", "F"],
  [7, "Alois", "Čárový", "M"],
  [8, "Hedvika", "Čárová", "F"],
  [9, "Čeněk", "Čárový", "M"],
];
// 1. svazek se čtyřmi dětmi, 2. bez partnerky se dvěma, 3. bez dětí
const families = [
  [1, 1, 2, [4, 5, 6, 7], "21 NOV 1905"],
  [2, 1, null, [8, 9], null],
  [3, 1, 3, [], "15 JUN 1920"],
];
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (const [id, given, surname, sex] of people) {
  lines.push(`0 @I${id}@ INDI`, `1 NAME ${given} /${surname}/`, `1 SEX ${sex}`);
  for (const [f, h, w, kids] of families) {
    if (h === id || w === id) lines.push(`1 FAMS @F${f}@`);
    if (kids.includes(id)) lines.push(`1 FAMC @F${f}@`);
  }
}
for (const [f, h, w, kids, date] of families) {
  lines.push(`0 @F${f}@ FAM`, `1 HUSB @I${h}@`, ...(w ? [`1 WIFE @I${w}@`] : []), ...(date ? ["1 MARR", `2 DATE ${date}`, "2 PLAC Lhotka"] : []), ...kids.map((k) => `1 CHIL @I${k}@`));
}
lines.push("0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

after(async () => {
  await driver?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles'); localStorage.removeItem('treeLook');").catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

/** Úseky čar k dětem podél řady (`x1`–`x2` ve výšce `y`, na šířku s prohozenými osami) a popisky svateb. */
const scene = (horizontal) =>
  driver.executeScript(
    `
    const swap = arguments[0];
    const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node"));
    const bars = [];
    [...svg.querySelectorAll("path.edge:not(.union)")].forEach((p, edge) => {
      let x = 0, y = 0;
      for (const [, c, args] of p.getAttribute("d").matchAll(/([MLHV])([^MLHV]*)/g)) {
        const n = args.trim().split(/[ ,]+/).map(Number);
        const [px, py] = [x, y];
        if (c === "H") x = n[0];
        else if (c === "V") y = n[0];
        else [x, y] = n;
        if (c === "M") continue;
        const [a, b, u, v] = swap ? [py, y, px, x] : [px, x, py, y];
        if (u === v && a !== b) bars.push({ edge, x1: Math.min(a, b), x2: Math.max(a, b), y: u });
      }
    });
    const labels = [...svg.querySelectorAll("rect.label-bg")].map((r) => {
      const b = r.getBBox();
      return swap ? { x1: b.y, x2: b.y + b.height, y1: b.x, y2: b.x + b.width } : { x1: b.x, x2: b.x + b.width, y1: b.y, y2: b.y + b.height };
    });
    return { bars, labels };
  `,
    horizontal,
  );

/** Svazek bez partnera: čárkovaná čára končí u rámečku „Partner neznámý“, který nepřekrývá žádný box. */
async function checkUnknownPartner(what) {
  const r = await driver.executeScript(`
    const box = (e) => { const b = e.getBoundingClientRect(); return { l: b.left, t: b.top, r: b.right, b: b.bottom }; };
    return {
      unknown: [...document.querySelectorAll("g.blank.unknown")].filter((g) => g.textContent.includes("Partner neznámý")).map((g) => box(g.querySelector("rect"))),
      dashed: [...document.querySelectorAll("path.edge.union[stroke-dasharray]")].map(box),
      nodes: [...document.querySelectorAll("g.node rect.box")].map(box),
    };
  `);
  assert.equal(r.unknown.length, 1, `${what}: jeden rámeček`);
  const [u] = r.unknown;
  const near = (a, gap) => a.l < u.r + gap && u.l < a.r + gap && a.t < u.b + gap && u.t < a.b + gap;
  assert.ok(r.dashed.some((d) => near(d, 2)), `${what}: čára svazku vede k rámečku`);
  assert.ok(!r.nodes.some((n) => near(n, -1)), `${what}: rámeček nepřekrývá osobu`);
}

async function check(what, horizontal = false) {
  await el(By.css("svg g.node"));
  await settled();
  const { bars, labels } = await scene(horizontal);
  assert.equal(new Set(bars.map((b) => b.edge)).size, 2, `${what}: čáry k dětem dvou svazků`);
  assert.ok(labels.length >= 2, `${what}: popisky svateb`);
  bars.forEach((a, i) =>
    bars.slice(i + 1).forEach((b) => {
      if (a.edge !== b.edge) assert.ok(Math.abs(a.y - b.y) >= 4 || a.x2 < b.x1 || b.x2 < a.x1, `${what}: čáry splývají ${JSON.stringify([a, b])}`);
    }),
  );
  for (const l of labels) for (const b of bars) assert.ok(b.y < l.y1 || b.y > l.y2 || b.x2 < l.x1 || b.x1 > l.x2, `${what}: popisek leží přes čáru ${JSON.stringify([l, b])}`);
}

test("strom: čáry k dětem různých svazků nesplývají a popisek svatby neleží přes ně", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Čáry svazků' }]));" +
      "localStorage.setItem('openLastOnStart', 'true'); localStorage.removeItem('treeLook');",
    saved,
  );
  await driver.navigate().refresh();
  await click(containing("Čárový Karel", "button"));
  await el(containing("Karel Čárový", "h1"));
  await click(By.css("[data-view=tree]"));
  await click(By.css('button[data-mode="descendants"]'));
  await check("na výšku");
  await checkUnknownPartner("na výšku");
  await treeLook();
  await click(By.xpath("//aside[contains(@class,'tree-settings')]//button[normalize-space(.)='Na šířku']"));
  await check("na šířku", true);
  await checkUnknownPartner("na šířku");
  await treeLook();
  await click(By.xpath("//aside[contains(@class,'tree-settings')]//button[normalize-space(.)='Na výšku']"));
  await settled();
  await treeLook();
  await click(By.css("[data-option='partner-below']"));
  await settled();
  await checkUnknownPartner("partner pod osobou");
  await treeLook();
  await click(By.css("[data-option='partner-below']"));
  await settled();
});

test("uložené rozložení: čáry nesplývají", async () => {
  await editLayout();
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length === people.length, 10000);
  await check("rozložení");
});
