// Snímky na web (site/img/*.webp) ze skutečného programu. Rodina je smyšlená.
// Každý snímek je jedna scéna; spouští je web/shoot.sh.
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, By, byText, click, containing, driver, el, settled, useApp } from "../../e2e/helpers.mjs";
import { button, inTop } from "../../e2e/records.mjs";
import { scene, tidy, wait } from "../camera.mjs";

const OUT = process.env.WEB_SHOTS_OUT ?? "/tmp/atavia-web";

/** Osoba: [id, jméno, příjmení, pohlaví, narození, úmrtí, povolání, rodina rodičů]; „+“ za datem = má zápis v matrice. */
const PEOPLE = [
  [1, "Jaroslav", "Dvořák", "M", "7 MAY 1910+|Telč", "1985+|Jihlava", "učitel", 1],
  [2, "Jindřich", "Dvořák", "M", "12 MAR 1885+|Telč", "4 NOV 1950+|Telč", "kovář", 2],
  [3, "Marie", "Šimková", "F", "2 FEB 1889+|Třebíč", "1962|Telč", "", 3],
  [4, "Josef", "Dvořák", "M", "9 SEP 1852+|Telč", "1921+|Telč", "rolník", 4],
  [5, "Anna", "Benešová", "F", "17 JUL 1856+|Mrákotín", "1930|Telč", "", 5],
  [6, "Jan", "Šimek", "M", "23 JUN 1860+|Třebíč", "1925+|Třebíč", "krejčí", 6],
  [7, "Božena", "Kubátová", "F", "5 DEC 1863+|Třebíč", "1940|Třebíč", "", 7],
  [8, "František", "Dvořák", "M", "3 OCT 1820+|Telč", "1880+|Telč", "rolník", 8],
  [9, "Kateřina", "Novotná", "F", "1825|Dačice", "1890|Telč", "", 9],
  [10, "Václav", "Beneš", "M", "14 SEP 1825+|Mrákotín", "1890|Mrákotín", "mlynář", 10],
  [11, "Josefa", "Pokorná", "F", "1830|Mrákotín", "|", "", 11],
  [12, "Martin", "Šimek", "M", "8 NOV 1826+|Třebíč", "1884+|Třebíč", "krejčí", 12],
  [13, "Terezie", "Doležalová", "F", "1833|Třebíč", "1901|Třebíč", "", 13],
  [14, "Pavel", "Kubát", "M", "1830|Třebíč", "1888|Třebíč", "koželuh", 14],
  [15, "Rozálie", "Tichá", "F", "|", "|", "", 15],
  [16, "Jakub", "Dvořák", "M", "1788|Telč", "1851|Telč", "chalupník"],
  [17, "Mariana", "Nováková", "F", "1794|Mrákotín", "1860|Telč", ""],
  [18, "Matouš", "Novotný", "M", "1796|Dačice", "1859|Dačice", ""],
  [19, "Barbora", "Malá", "F", "1801|Dačice", "1866|Dačice", ""],
  [20, "Matěj", "Beneš", "M", "1791|Mrákotín", "1848|Mrákotín", "mlynář"],
  [21, "Dorota", "Veselá", "F", "1799|Studená", "1871|Mrákotín", ""],
  [22, "Vít", "Pokorný", "M", "1802|Mrákotín", "1865|Mrákotín", ""],
  [23, "Apolena", "Křížová", "F", "1806|Krasonice", "1874|Mrákotín", ""],
  [24, "Tomáš", "Šimek", "M", "1795|Třebíč", "1861|Třebíč", "krejčí"],
  [25, "Ludmila", "Horáková", "F", "1800|Třebíč", "1869|Třebíč", ""],
  [26, "Antonín", "Doležal", "M", "1804|Třebíč", "1872|Třebíč", ""],
  [27, "Veronika", "Dušková", "F", "1809|Polná", "1880|Třebíč", ""],
  [28, "Vojtěch", "Kubát", "M", "1798|Třebíč", "1857|Třebíč", "koželuh"],
  [29, "Magdaléna", "Svobodová", "F", "1805|Třebíč", "1870|Třebíč", ""],
  [30, "Ondřej", "Tichý", "M", "1803|Jihlava", "1868|Jihlava", ""],
  [31, "Rozina", "Zemanová", "F", "1808|Jihlava", "1875|Jihlava", ""],
  // sourozenci a potomci
  [40, "Karel", "Dvořák", "M", "1919|Telč", "1994|Brno", "", 1],
  [41, "Ludmila", "Dvořáková", "F", "1913|Telč", "2001|Telč", "", 1],
  [42, "Božena", "Dvořáková", "F", "1890|Telč", "1968|Dačice", "", 2],
  [43, "Věra", "Horáková", "F", "1914|Jihlava", "1999|Jihlava", ""],
  [44, "Petr", "Dvořák", "M", "1940|Jihlava", "2012|Jihlava", "", 20],
  [45, "Eva", "Dvořáková", "F", "1943|Jihlava", "2020|Brno", "", 20],
  [46, "Hana", "Kratochvílová", "F", "1921|Brno", "2003|Brno", ""],
  [47, "Jiří", "Dvořák", "M", "1947|Brno", "2019|Brno", "", 21],
  [48, "Jana", "Dvořáková", "F", "1951|Brno", "2021|Brno", "", 21],
  [49, "Emil", "Kovář", "M", "1908|Telč", "1979|Telč", "truhlář"],
  [50, "Zdeněk", "Kovář", "M", "1937|Telč", "2009|Telč", "", 22],
  [51, "Alena", "Kovářová", "F", "1941|Telč", "2016|Praha", "", 22],
];
/** Svazek: [id, muž, žena, svatba]. */
const FAMILIES = [
  [1, 2, 3, "14 JUN 1908+|Telč"], [2, 4, 5, "20 NOV 1883+|Telč"], [3, 6, 7, "15 FEB 1887+|Třebíč"],
  [4, 8, 9, "|"], [5, 10, 11, "1852|Mrákotín"], [6, 12, 13, "30 JAN 1855+|Třebíč"], [7, 14, 15, "|"],
  [8, 16, 17, "1815|Telč"], [9, 18, 19, "|"], [10, 20, 21, "|"], [11, 22, 23, "|"], [12, 24, 25, "|"], [13, 26, 27, "|"],
  [14, 28, 29, "|"], [15, 30, 31, "|"], [20, 1, 43, "1938|Jihlava"], [21, 40, 46, "1945|Brno"], [22, 49, 41, "1935|Telč"],
];
const SOURCES = { BIRT: "Matrika N Telč 1843–1912", DEAT: "Matrika Z Telč 1870–1950", MARR: "Matrika O Telč 1850–1910" };
const event = (tag, value) => {
  const [date, place] = value.split("|");
  if (!date) return tag === "DEAT" ? "1 DEAT Y\n" : "";
  const proof = date.endsWith("+") ? `2 SOUR @${tag}@\n3 PAGE fol. ${20 + date.length * 7}\n` : "";
  return `1 ${tag}\n2 DATE ${date.replace("+", "")}\n2 PLAC ${place}\n${proof}`;
};
const GEDCOM = [
  "0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n",
  ...PEOPLE.map(([id, given, surname, sex, birth, death, work, parents]) =>
    `0 @I${id}@ INDI\n1 NAME ${given} /${surname}/\n1 SEX ${sex}\n${event("BIRT", birth)}${event("DEAT", death)}` +
    (work ? `1 OCCU ${work}\n` : "") + (parents ? `1 FAMC @F${parents}@\n` : "") +
    FAMILIES.filter((f) => f[1] === id || f[2] === id).map((f) => `1 FAMS @F${f[0]}@\n`).join("")),
  ...FAMILIES.map(([id, husband, wife, wedding]) =>
    `0 @F${id}@ FAM\n1 HUSB @I${husband}@\n1 WIFE @I${wife}@\n${event("MARR", wedding)}` +
    PEOPLE.filter((p) => p[7] === id).map((p) => `1 CHIL @I${p[0]}@\n`).join("")),
  ...Object.entries(SOURCES).map(([id, title]) => `0 @${id}@ SOUR\n1 TITL ${title}\n`),
  "0 TRLR\n",
].join("");

/** Uloží snímek okna, nebo jen jeho části (prvek a okraj kolem něj). */
async function shoot(name, target, margin = 0) {
  await settled();
  await wait(700);
  await driver.executeScript("document.activeElement?.blur()");
  writeFileSync(path.join(OUT, `${name}.png`), await driver.takeScreenshot(), "base64");
  const rect = target
    ? await driver.executeScript("const r = arguments[0].getBoundingClientRect(); return [r.x, r.y, r.right, r.bottom]", await el(target))
    : null;
  writeFileSync(path.join(OUT, `${name}.json`), JSON.stringify(rect && [rect[0] - margin, rect[1] - margin, rect[2] + margin, rect[3] + margin]));
}
const listed = (given, surname) =>
  By.xpath(`//ul[contains(@class,'people')]//button[contains(@data-name,'${given}')][contains(@data-name,'${surname}')]`);
const showList = async (on) => {
  const hidden = (await driver.findElements(By.css("[data-list-strip]"))).length > 0;
  if (hidden === on) await click(By.css("[data-list-toggle]"));
};
const person = async (given, surname) => {
  await showList(true);
  await click(byText("Karta osoby", "button"));
  await click(listed(given, surname));
  await el(containing(given, "h1"));
};
/** Nastaví počet zobrazených generací (první počítadlo nad stromem). */
async function generations(n) {
  for (let i = 0; i < 20; i++) {
    const done = await driver.executeScript(
      `const s = document.querySelector(".toolbar .stepper"), now = Number(s.querySelector(".count").dataset.shown);
       const b = s.querySelectorAll("button")[now > arguments[0] ? 0 : 2];
       if (now === arguments[0] || b.disabled) return true; b.click(); return false`, n);
    await wait(500);
    if (done) return;
  }
}
const whole = async () => {
  await click(byText("Celý strom", "button"));
  await wait(1200);
};

useApp({ inlineCard: true });

scene("příprava rodokmenu", async () => {
  mkdirSync(OUT, { recursive: true });
  await driver.manage().window().setRect({ width: 1280, height: 800 });
  const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-web-"));
  const [ged, saved] = [path.join(dir, "Dvořákovi.ged"), path.join(dir, "Dvořákovi.atavia")];
  writeFileSync(ged, GEDCOM);
  const failed = await driver.executeAsyncScript(
    "const done = arguments[2]; window.__TAURI_INTERNALS__.invoke('gedcom_import', { path: arguments[0], options: {}, saveTo: arguments[1] }).then(() => done(null), (e) => done(String(e?.message ?? e)))",
    ged,
    saved,
  );
  if (failed) throw new Error(failed);
  await driver.executeScript(
    "for (const k of ['treeLook', 'treeSettingsOpen', 'layout']) localStorage.removeItem(k); localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Dvořákovi' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await person("Jaroslav", "Dvořák");
  await tidy();
});

scene("dolozene", async (name) => {
  await click(byText("Strom", "button"));
  await ancestorsTree();
  await click(By.css("[data-tree-settings]"));
  await click(By.css("[data-option=evidence]"));
  await click(By.css("[data-tree-settings]"));
  await generations(3);
  await showList(false);
  await whole();
  await shoot(name);
});

scene("vejir", async (name) => {
  await click(byText("Vějíř", "button"));
  await wait(1000);
  await generations(4);
  await whole();
  await shoot(name);
});

scene("rozrod", async (name) => {
  await person("Josef", "Dvořák");
  await click(byText("Strom", "button"));
  await click(By.css('button[data-mode="descendants"]'));
  await wait(800);
  await showList(false);
  await whole();
  await shoot(name);
});

scene("karta", async (name) => {
  // širší okno, aby se vedle sebe vešly oba sloupce karty
  await driver.manage().window().setRect({ width: 1440, height: 900 });
  await person("Jindřich", "Dvořák");
  await shoot(name);
});

scene("zivotopis", async (name) => {
  await click(byText("Životopis", "button"));
  await inTop(button("Zavřít"));
  // bez zaoblení, ať v rozích snímku neprosvítá okno pod ním
  await driver.executeScript("arguments[0].style.borderRadius = 0", await el(By.css("[aria-modal]")));
  await shoot(name, By.css("[aria-modal]"));
  await (await inTop(button("Zavřít"))).click();
});
