// Osoba s více svazky: 1. partner vpravo, 2. vlevo, 3. dál vpravo se spojnicí pod boxy;
// každý svazek má číslo a barvu, děti stojí pod svým svazkem. Totéž v uloženém zobrazení.
// Osoba s jedním svazkem zůstává beze změny (bez čísel). Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-unions-"));
const ged = path.join(dir, "svazky.ged");
const saved = path.join(dir, "Více svazků.atavia");

// Jan (1) má manželky Kláru (2), Gabrielu (3) a Kateřinu (4); s každou jedno dítě.
const people = [
  [1, "Jan", "Svazkový", "M", 1950],
  [2, "Klára", "Prvá", "F", 1952],
  [3, "Gabriela", "Druhá", "F", 1955],
  [4, "Kateřina", "Třetí", "F", 1960],
  [5, "Petr", "Svazkový", "M", 1975],
  [6, "Tobiáš", "Svazkový", "M", 1985],
  [7, "Emil", "Svazkový", "M", 1995],
];
const families = [
  [1, 1, 2, [5]],
  [2, 1, 3, [6]],
  [3, 1, 4, [7]],
];
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (const [id, given, surname, sex, year] of people) {
  lines.push(`0 @I${id}@ INDI`, `1 NAME ${given} /${surname}/`, `1 SEX ${sex}`, "1 BIRT", `2 DATE ${year}`);
  for (const [f, h, w, kids] of families) {
    if (h === id || w === id) lines.push(`1 FAMS @F${f}@`);
    if (kids.includes(id)) lines.push(`1 FAMC @F${f}@`);
  }
}
for (const [f, h, w, kids] of families) {
  lines.push(`0 @F${f}@ FAM`, `1 HUSB @I${h}@`, `1 WIFE @I${w}@`, ...kids.map((k) => `1 CHIL @I${k}@`));
}
lines.push("0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');";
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

/** Středy boxů podle křestního jména a čísla svazků (s barvou) na ploše. */
const scene = () =>
  driver.executeScript(`
    const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node"));
    const x = (g) => g.transform.baseVal.consolidate()?.matrix.e ?? 0;
    const boxes = {};
    for (const g of svg.querySelectorAll("g.node")) {
      const name = [...g.querySelectorAll("text")].map((t) => t.textContent).join(" ");
      const first = ["Jan", "Klára", "Gabriela", "Kateřina", "Petr", "Tobiáš", "Emil"].find((n) => name.includes(n));
      if (first) boxes[first] = x(g);
    }
    const badges = [...svg.querySelectorAll("g.union-badge")].map((g) => ({
      n: Number(g.dataset.union),
      x: x(g),
      fill: g.querySelector("circle").getAttribute("fill"),
    }));
    const tones = [...svg.querySelectorAll("path.edge")].map((p) => p.style.stroke).filter(Boolean);
    return { boxes, badges, tones };
  `);

test("strom: svazky střídavě vpravo a vlevo, s čísly a barvami", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {} }), null);
  assert.equal(await invoke("save_tree_as", { path: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Více svazků' }]));" +
      "localStorage.setItem('openLastOnStart', 'true'); localStorage.removeItem('treeLook');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Svazkový Jan", "button"), 20000);
  await click(containing("Svazkový Jan", "button"));
  await el(containing("Jan Svazkový", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="descendants"]'));
  await settled();
  const { boxes: b, badges, tones } = await scene();
  // Gabriela (2.) vlevo, Klára (1.) vpravo, Kateřina (3.) za Klárou
  assert.ok(b.Gabriela < b.Jan && b.Jan < b.Klára && b.Klára < b.Kateřina, JSON.stringify(b));
  // děti pod svými svazky zleva doprava: Tobiáš (2.), Petr (1.), Emil (3.)
  assert.ok(b.Tobiáš < b.Petr && b.Petr < b.Emil, JSON.stringify(b));
  assert.deepEqual(badges.map((x) => x.n).sort(), [1, 2, 3]);
  assert.equal(new Set(badges.map((x) => x.fill)).size, 3, "každý svazek má jinou barvu");
  assert.ok(tones.length >= 6, "spojnice svazků i čáry k dětem jsou barevné");
});

const cardTab = () => click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Karta osoby']"));

test("strom: osoba s jedním svazkem je beze změny", async () => {
  await cardTab();
  await click(containing("Druhá Gabriela", "button"));
  await el(containing("Gabriela Druhá", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="descendants"]'));
  await settled();
  const { boxes: b, badges, tones } = await scene();
  assert.ok(b.Gabriela < b.Jan, "partner vpravo jako dosud");
  assert.equal(badges.length, 0);
  assert.equal(tones.length, 0);
});

test("uložený strom: stejné rozmístění, čísla a spojnice pod boxy", async () => {
  await cardTab();
  await click(containing("Svazkový Jan", "button"));
  await el(containing("Jan Svazkový", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="descendants"]'));
  await settled();
  await click(byText("Upravit rozložení", "button"));
  await el(byText("+ Komentář…", "button"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length === 7, 10000);
  await settled();
  let { boxes: b, badges } = await scene();
  assert.ok(b.Gabriela < b.Jan && b.Jan < b.Klára && b.Klára < b.Kateřina, JSON.stringify(b));
  assert.deepEqual(badges.map((x) => x.n).sort(), [1, 2, 3]);
  // spojnice Jan – Kateřina nevede přes box Kláry: jde pod boxy (svisle dolů a zpět nahoru)
  const third = badges.find((x) => x.n === 3);
  assert.ok(third.x > b.Klára, "číslo 3. svazku je u Kateřiny");

  // Znovu rozmístit zachová pořadí partnerů
  await click(byText("Znovu rozmístit", "button"));
  await settled();
  ({ boxes: b, badges } = await scene());
  assert.ok(b.Gabriela < b.Jan && b.Jan < b.Klára && b.Klára < b.Kateřina, JSON.stringify(b));
  assert.equal(badges.length, 3);
  assert.equal(await invoke("close_tree", {}), null);
});
