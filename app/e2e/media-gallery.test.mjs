// Galerie v okně Fotky a soubory: skupiny podle let, hledání podle osoby, listování ve stejném
// pořadí, návrat na stejné místo a přepínač Galerie / Tabulka. Rodina je smyšlená.
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, containing, driver, el, gone, menu, newTreeWithPerson, type, useApp } from "./helpers.mjs";
import { inTop, press } from "./records.mjs";

useApp();

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-gallery-"));
async function image(name, color) {
  const data = await driver.executeScript(
    "const c = document.createElement('canvas'); c.width = 280; c.height = 200; const x = c.getContext('2d');" +
      "x.fillStyle = arguments[0]; x.fillRect(0, 0, 280, 200); return c.toDataURL('image/png').split(',')[1]",
    color,
  );
  writeFileSync(path.join(dir, name), data, "base64");
}
const photo = (file, title, year, level = 1) => `${level} OBJE\n${level + 1} FILE ${file}\n${level + 1} TITL ${title}\n${year ? `${level + 1} DATE ${year}\n` : ""}`;
/** Co galerie ukazuje: [nadpis, [název | osoby …]] po skupinách. */
const shown = () =>
  driver.executeScript(
    `return [...document.querySelectorAll("[aria-modal] .list section")].map((s) => [s.querySelector("h3").textContent.trim(),
       [...s.querySelectorAll(".photo")].map((p) => p.querySelector(".name").textContent.trim() + " | " + p.querySelector(".who").textContent.trim())])`,
  );
const waitShown = async (expected) => {
  let last;
  await driver
    .wait(async () => JSON.stringify((last = await shown())) === JSON.stringify(expected), 10000)
    .catch(() => assert.deepEqual(last, expected));
};
const SEARCH = By.css("[aria-modal] input[type=search]");
const marks = () => driver.executeScript(`return [...document.querySelectorAll("[aria-modal] .who mark")].map((m) => m.textContent).join()`);

const WEDDING = "Svatba, 1931 | Jan Dvořák, Ludmila Horáková";
const SCAN = "Zápis o narození | Jan Dvořák";
const YARD = "Rodina na dvoře, 1952 | Jan Dvořák a 3 další";
const MILL = "U mlýna | Vojtěch Horák";

test("galerie podle let ukáže, kdo na fotce je", async () => {
  await newTreeWithPerson();
  for (const [name, color] of [["svatba", "#8d7350"], ["zapis", "#efe3c8"], ["dvur", "#45443f"], ["mlyn", "#857a66"]]) await image(`${name}.png`, color);
  const yard = photo("dvur.png", "Rodina na dvoře", 1952);
  const ged = path.join(dir, "rodina.ged");
  writeFileSync(
    ged,
    "0 HEAD\n1 SOUR SKRIPT\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n" +
      `0 @1@ INDI\n1 NAME Jan /Dvořák/\n1 SEX M\n1 BIRT\n2 DATE 3 APR 1885\n2 PLAC Litomyšl\n2 SOUR @s@\n${photo("zapis.png", "Zápis o narození", "", 3)}${photo("svatba.png", "Svatba", 1931)}${yard}` +
      `0 @2@ INDI\n1 NAME Ludmila /Horáková/\n1 SEX F\n${photo("svatba.png", "Svatba", 1931)}${yard}` +
      `0 @3@ INDI\n1 NAME Vojtěch /Horák/\n1 SEX M\n${photo("mlyn.png", "U mlýna", "")}${yard}` +
      `0 @4@ INDI\n1 NAME Anna /Benešová/\n1 SEX F\n${yard}` +
      "0 @s@ SOUR\n1 TITL Matrika Lhota\n0 TRLR\n",
  );
  await driver.executeScript("window.__mergePick = arguments[0]", ged);
  await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
  await press("Pokračovat");
  await press("Spojit rodokmeny");
  await gone(By.css("[aria-modal]"));

  await menu("Rodokmen", "Fotky a soubory");
  await waitShown([
    ["Před rokem 1900 1 soubor", [SCAN]],
    ["1900–1949 1 soubor", [WEDDING]],
    ["Od roku 1950 1 soubor", [YARD]],
    ["Bez roku 1 soubor", [MILL]],
  ]);
  // obrázky se opravdu načetly
  await driver.wait(
    () => driver.executeScript(`const i = [...document.querySelectorAll("[aria-modal] .photo img")]; return i.length === 4 && i.every((x) => x.naturalWidth > 0)`),
    10000,
  );
  await el(containing("Uvnitř rodokmenu: 4 soubory"));
});

test("hledání najde i osobu a ukáže ji první", async () => {
  await type(SEARCH, "horák");
  await waitShown([
    ["1900–1949 1 soubor", [WEDDING]],
    ["Od roku 1950 1 soubor", ["Rodina na dvoře, 1952 | Ludmila Horáková a 3 další"]],
    ["Bez roku 1 soubor", [MILL]],
  ]);
  assert.equal(await marks(), "Horák,Horák,Horák");
  await el(containing("3 z 4 souborů"));
  // detail listuje jen nalezenými a ve stejném pořadí; po zavření je naposledy otevřený označený
  await (await inTop(By.css(".photo"))).click();
  await el(containing("1 / 3"));
  await press("›");
  await el(containing("2 / 3"));
  await press("Zavřít");
  await driver.wait(
    () =>
      driver.executeScript(
        `const list = document.querySelector("[aria-modal] .list"), on = list?.querySelector(".photo.on");
         return !!on && on.textContent.includes("Rodina na dvoře") && on.getBoundingClientRect().bottom <= list.getBoundingClientRect().bottom + 1`,
      ),
    10000,
    "naposledy otevřený soubor má být orámovaný a vidět",
  );
  await type(SEARCH, "jan horák");
  await waitShown([
    ["1900–1949 1 soubor", [WEDDING]],
    ["Od roku 1950 1 soubor", [YARD]],
  ]);
});

test("hledání podle rozmezí let, roku, místa a druhu události", async () => {
  await type(SEARCH, "1930–1955");
  await waitShown([
    ["1900–1949 1 soubor", [WEDDING]],
    ["Od roku 1950 1 soubor", [YARD]],
  ]);
  // sken rok ani místo nemá, má je narození, u kterého je snímkem
  for (const query of ["1885", "1880-90", "litomyšl", "narození litomyšl", "rodný list"]) {
    await type(SEARCH, query);
    await waitShown([["Před rokem 1900 1 soubor", [SCAN]]]);
  }
});

test("tabulka zůstala pod přepínačem a volba se pamatuje", async () => {
  await type(SEARCH, "mlýna");
  await press("Tabulka");
  const row = await inTop(By.css("tbody tr"));
  assert.match(await row.getText(), /U mlýna[\s\S]*1 osoba[\s\S]*Vojtěch Horák/);
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
  await menu("Rodokmen", "Fotky a soubory");
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal] tbody tr"))).length === 4, 10000);
  await press("Galerie");
  await el(By.css("[aria-modal] .photo"));
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
});

test("z karty osoby se galerie otevře jen s jejími soubory", async () => {
  // zapamatovaná tabulka odkazu na galerii nevadí a zůstane zapamatovaná
  await driver.executeScript("localStorage.setItem('atavia.media.view', 'table')");
  await (await el(By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.),'Horáková Ludmila')]`))).click();
  await el(By.xpath("//section[contains(@class,'media')]//h2[contains(.,'(2)')]"));
  await (await el(By.css("[data-person-gallery]"))).click();
  await waitShown([
    ["1900–1949 1 soubor", [WEDDING]],
    ["Od roku 1950 1 soubor", ["Rodina na dvoře, 1952 | Ludmila Horáková a 3 další"]],
  ]);
  await el(containing("Jen soubory osoby"));
  await press("Ukázat všechny");
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal] .photo"))).length === 4, 10000);
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
  // z nabídky zase všechno, v zapamatované tabulce
  await menu("Rodokmen", "Fotky a soubory");
  await driver.wait(async () => (await driver.findElements(By.css("[aria-modal] tbody tr"))).length === 4, 10000);
});
