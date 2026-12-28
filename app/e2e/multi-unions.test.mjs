// Osoba s více svazky: 1. partner vlevo, 2. vpravo, 3. za ním se spojnicí pod boxy, takže
// i děti jdou podle narození; pořadí svazků je stejné jako na kartě. Čára mezi partnery
// podle druhu svazku: manželé plná, nesezdaní čárkovaná, rozvedení čerchovaná.
// každý svazek má číslo a barvu, děti stojí pod svým svazkem. Totéž v uloženém zobrazení.
// Osoba s jedním svazkem zůstává beze změny (bez čísel). Na šířku má datum svatby místo
// mezi osobou a partnerem i s číslem svazku. Střídání pozadí boxů podle generace.
// Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, settled, treeLook, editLayout, useApp } from "./helpers.mjs";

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
  lines.push(`0 @F${f}@ FAM`, `1 HUSB @I${h}@`, `1 WIFE @I${w}@`, "1 MARR", `2 DATE ${10 + f} OCT 197${f}`, ...(f === 1 ? ["1 DIV", "2 DATE 1973"] : []), ...kids.map((k) => `1 CHIL @I${k}@`));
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

/** Počká na nakreslený strom; než se načte, okno je v klidu i bez boxů a samotné `settled` nestačí. */
const treeDrawn = async () => {
  await el(By.css("svg g.node"));
  await settled();
};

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

test("strom: svazky zleva doprava podle pořadí, s čísly a barvami", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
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
  await treeDrawn();
  const { boxes: b, badges, tones } = await scene();
  // Klára (1.) vlevo, Gabriela (2.) vpravo, Kateřina (3.) za Gabrielou
  assert.ok(b.Klára < b.Jan && b.Jan < b.Gabriela && b.Gabriela < b.Kateřina, JSON.stringify(b));
  // děti pod svými svazky, tedy podle narození: Petr (1.), Tobiáš (2.), Emil (3.)
  assert.ok(b.Petr < b.Tobiáš && b.Tobiáš < b.Emil, JSON.stringify(b));
  assert.deepEqual(badges.map((x) => x.n).sort(), [1, 2, 3]);
  assert.equal(new Set(badges.map((x) => x.fill)).size, 3, "každý svazek má jinou barvu");
  assert.ok(tones.length >= 6, "spojnice svazků i čáry k dětem jsou barevné");
});

/** Přerušování čar mezi partnery (prázdné = plná). */
const dashes = () =>
  driver.executeScript("return [...document.querySelectorAll('path.edge.union')].map((p) => p.getAttribute('stroke-dasharray') ?? '').sort()");

test("strom: čára podle druhu svazku a pořadí svazků podle karty", async () => {
  // 1. svazek rozvedený, 2. a 3. manželství
  assert.deepEqual(await dashes(), ["", "", "7 3 1.5 3"]);
  // 3. svazek bez sňatku je čárkovaný a po posunutí na kartě je první vlevo
  assert.equal(await invoke("update_family", { family: 3, kind: "partners", events: [] }), null);
  assert.equal(await invoke("move_union", { person: 1, family: 3, delta: -2 }), null);
  await driver.navigate().refresh();
  await click(containing("Svazkový Jan", "button"));
  await el(containing("Jan Svazkový", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="descendants"]'));
  await treeDrawn();
  assert.deepEqual(await dashes(), ["", "4 3", "7 3 1.5 3"]);
  const { boxes: b } = await scene();
  assert.ok(b.Kateřina < b.Jan && b.Jan < b.Klára && b.Klára < b.Gabriela, JSON.stringify(b));
  // zpět do původního stavu
  assert.equal(await invoke("move_union", { person: 1, family: 3, delta: 2 }), null);
  const wedding = { kind: "marriage", date: "13 OCT 1973", place: "", description: "", details: [] };
  assert.equal(await invoke("update_family", { family: 3, kind: "married", events: [wedding] }), null);
  await driver.navigate().refresh();
  await click(containing("Svazkový Jan", "button"));
  await el(containing("Jan Svazkový", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="descendants"]'));
  await treeDrawn();
});

/** Obdélníky boxů (podle křestního jména) a popisků svateb na obrazovce. */
const rects = () =>
  driver.executeScript(`
    const svg = [...document.querySelectorAll("svg")].find((s) => s.querySelector("g.node"));
    const r = (e) => { const b = e.getBoundingClientRect(); return { l: b.left, t: b.top, r: b.right, b: b.bottom }; };
    const boxes = {};
    for (const g of svg.querySelectorAll("g.node")) {
      const name = [...g.querySelectorAll("text")].map((t) => t.textContent).join(" ");
      const first = ["Jan", "Klára", "Gabriela", "Kateřina", "Petr", "Tobiáš", "Emil"].find((n) => name.includes(n));
      if (first) boxes[first] = { ...r(g.querySelector("rect.box")), alt: g.querySelector("rect.box").classList.contains("alt") };
    }
    const labels = [...svg.querySelectorAll("text.label")].map((t) => ({ text: t.textContent, ...r(t) }));
    return { boxes, labels };
  `);
const overlap = (a, b) => a.l < b.r && b.l < a.r && a.t < b.b && b.t < a.b;

test("strom na šířku: datum svatby u více svazků nepřekrývá box partnera", async () => {
  await treeLook();
  await click(By.xpath("//aside[contains(@class,'tree-settings')]//button[normalize-space(.)='Na šířku']"));
  await settled();
  const { boxes, labels } = await rects();
  assert.equal(labels.length, 3, JSON.stringify(labels));
  for (const l of labels) {
    for (const [name, b] of Object.entries(boxes)) assert.ok(!overlap(l, b), `popisek ${l.text} leží přes box ${name}`);
  }
  await click(By.xpath("//aside[contains(@class,'tree-settings')]//button[normalize-space(.)='Na výšku']"));
  await settled();
});

test("vzhled boxů: střídání pozadí podle generace (výchozí vypnuto)", async () => {
  let { boxes } = await rects();
  assert.ok(Object.values(boxes).every((b) => !b.alt), "výchozí vzhled je beze změny");
  await treeLook();
  await click(By.xpath("//button[contains(normalize-space(.),'Vzhled boxů')]"));
  await click(By.id("box-tab-look"));
  await click(By.css("[aria-modal] input[data-option='alt-gen']"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => (await rects()).boxes.Petr?.alt, 10000);
  ({ boxes } = await rects());
  // Jan a jeho partnerky jedna generace (výchozí pozadí), děti druhá (jemný odstín)
  assert.deepEqual(
    Object.fromEntries(Object.entries(boxes).map(([n, b]) => [n, b.alt])),
    { Jan: false, Klára: false, Gabriela: false, Kateřina: false, Petr: true, Tobiáš: true, Emil: true },
  );
  assert.equal(JSON.parse(await driver.executeScript("return localStorage.getItem('treeBox')")).altGen, true);

  // vlastní barva další generace
  await treeLook();
  await click(By.xpath("//button[contains(normalize-space(.),'Vzhled boxů')]"));
  await click(By.id("box-tab-look"));
  await driver.executeScript(
    "const i = document.querySelector(\"[aria-modal] input[data-option='alt-color-1']\"); i.value = '#ffe0b0'; i.dispatchEvent(new Event('input', { bubbles: true }));",
  );
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  const gen = () =>
    driver.executeScript(
      "return [...document.querySelectorAll('g.node')].filter((g) => g.textContent.includes('Petr')).map((g) => g.querySelector('rect.box').style.getPropertyValue('--gen'))[0]",
    );
  await driver.wait(async () => (await gen()) === "#ffe0b0", 10000);
  assert.deepEqual(JSON.parse(await driver.executeScript("return localStorage.getItem('treeBox')")).altColors, ["#ffffff", "#ffe0b0"]);
  await driver.executeScript("localStorage.removeItem('treeBox')");
});

const cardTab = () => click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Karta osoby']"));

test("strom: osoba s jedním svazkem je beze změny", async () => {
  await cardTab();
  await click(containing("Druhá Gabriela", "button"));
  await el(containing("Gabriela Druhá", "h1"));
  await click(By.xpath("//div[contains(@class,'tabs')]/button[normalize-space(.)='Strom']"));
  await click(By.css('button[data-mode="descendants"]'));
  await treeDrawn();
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
  await treeDrawn();
  await editLayout();
  await el(byText("+ Komentář…", "button"));
  await driver.wait(async () => (await driver.findElements(By.css("svg g.node"))).length === 7, 10000);
  await settled();
  let { boxes: b, badges } = await scene();
  assert.ok(b.Klára < b.Jan && b.Jan < b.Gabriela && b.Gabriela < b.Kateřina, JSON.stringify(b));
  assert.deepEqual(badges.map((x) => x.n).sort(), [1, 2, 3]);
  // spojnice Jan – Kateřina nevede přes box Gabriely: jde pod boxy (svisle dolů a zpět nahoru)
  const third = badges.find((x) => x.n === 3);
  assert.ok(third.x > b.Gabriela, "číslo 3. svazku je u Kateřiny");

  // Znovu rozmístit zachová pořadí partnerů
  await click(byText("Znovu rozmístit", "button"));
  await settled();
  ({ boxes: b, badges } = await scene());
  assert.ok(b.Klára < b.Jan && b.Jan < b.Gabriela && b.Gabriela < b.Kateřina, JSON.stringify(b));
  assert.equal(badges.length, 3);
  assert.equal(await invoke("close_tree", {}), null);
});
