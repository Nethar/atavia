// „Nechat jen výřezy“: okno pro celý rodokmen a tlačítko v okně zápisu.
import assert from "node:assert/strict";
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { By, byText, click, containing, driver, el, gone, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-crops-"));
const press = (label) => click(By.xpath(`//*[@aria-modal]//button[starts-with(normalize-space(.), "${label}")][not(@disabled)]`));
const shot = async (name) => process.env.SHOT_CROPS && writeFileSync(path.join(process.env.SHOT_CROPS, name), await driver.takeScreenshot(), "base64");

/** Stránka matriky: řádky textu na papíře, `color` odliší obsah. */
async function image(name, w, h, color) {
  const data = await driver.executeScript(
    "const c = document.createElement('canvas'); c.width = arguments[0]; c.height = arguments[1]; const x = c.getContext('2d');" +
      "x.fillStyle = arguments[2]; x.fillRect(0, 0, c.width, c.height); x.fillStyle = '#5b4a32';" +
      "for (let y = 12; y < c.height - 6; y += 14) x.fillRect(14, y, c.width * (0.6 + 0.3 * Math.abs(Math.sin(y))), 3);" +
      "return c.toDataURL('image/png').split(',')[1]",
    w, h, color,
  );
  writeFileSync(path.join(dir, name), data, "base64");
}

const CROP = "4 _CROP\n5 LEFT 20\n5 TOP 60\n5 WIDTH 380\n5 HEIGHT 50\n";
const person = (n, name, page, images) =>
  `0 @p${n}@ INDI\n1 REFN v${n}\n1 NAME ${name}\n1 SEX M\n1 DEAT Y\n1 CHR\n2 DATE 185${n}\n2 SOUR @s@\n3 PAGE ${page}\n` +
  images.map(([file, title, crop]) => `3 OBJE\n4 FILE ${file}\n4 TITL ${title}\n${crop ? CROP : ""}`).join("");

async function openWindow() {
  await menu("Rodokmen", "Fotky a soubory");
  await press("⋯ Další");
  await press("Nechat jen výřezy…");
}
const boxes = () => driver.findElements(By.css("[aria-modal] .record > input"));
const states = async () => Promise.all((await boxes()).map((b) => b.isSelected()));
/** Zavře i okno Fotky a soubory, ze kterého se sem přišlo. */
const close = async () => {
  await click(byText("Zavřít", "button"));
  await gone(By.css("[aria-modal]"));
};
const cancel = async () => {
  await press("Zrušit");
  await close();
};

test("celý rodokmen: strana se odebere, výřez zůstane nebo se vystřihne", async () => {
  await newTreeWithPerson();
  await image("a.png", 420, 300, "#efe3c8");
  await image("b.png", 420, 300, "#e9dcc0");
  await image("c.png", 420, 300, "#f1e6cf");
  await image("d.png", 420, 300, "#ece0c5");
  await image("vyrez.png", 300, 60, "#f4ecd8");
  const ged = path.join(dir, "zapisy.ged");
  writeFileSync(
    ged,
    "0 HEAD\n1 SOUR SKRIPT\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n" +
      person(1, "Matouš /Výřezový/", "fol. 1", [["a.png", "Fol. 1, celá strana", true], ["vyrez.png", "Fol. 1, výřez"]]) +
      person(2, "Vavřinec /Rámečkový/", "fol. 2", [["b.png", "Fol. 2, celá strana", true]]) +
      person(3, "Prokop /Nejistý/", "fol. 3", [["c.png", "Fol. 3"], ["d.png", "Fol. 3, dole"]]) +
      person(4, "Havel /Stránkový/", "fol. 4", [["d.png", "Fol. 3, dole"]]) +
      "0 @s@ SOUR\n1 TITL Matrika narozených Tábor 1840–1860\n0 TRLR\n",
  );
  await driver.executeScript("window.__mergePick = arguments[0]", ged);
  await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
  await press("Pokračovat");
  await press("Spojit rodokmeny");
  await gone(By.css("[aria-modal]"));

  await openWindow();
  await el(containing("Výřez už je, odebere se celá strana (1)", "h3"));
  await el(containing("Výřez se vystřihne podle červeného rámečku (1)", "h3"));
  await el(containing("Není jisté, co je výřez (1)", "h3"));
  await el(containing("Jen celá strana bez rámečku: 1", "summary"));
  assert.deepEqual(await states(), [true, true, false]);
  // u nejistého zápisu vybere uživatel, co zůstane; druhý snímek má ještě jiná osoba
  await click(By.css("[aria-modal] .pick"));
  await el(containing("Havel Stránkový, Křest", "span"));
  assert.deepEqual(await states(), [true, true, true]);
  await shot("okno.png");
  await press("Nechat jen výřezy (3)");
  await gone(containing("Není jisté, co je výřez (1)", "h3"));
  await el(containing("jen výřez má 3 zápisy"));
  await close();

  // zbývá jen strana bez rámečku; Zpět vrátí všechno najednou
  await openWindow();
  await el(containing("Žádný zápis nemá celou stranu", "p"));
  await press("Zavřít");
  await gone(containing("Žádný zápis nemá celou stranu", "p"));
  await close();
  await click(By.css('button[title^="Zpět: výřez místo celé strany u 3 zápisů"]'));
  await openWindow();
  await el(containing("Výřez už je, odebere se celá strana (1)", "h3"));
  assert.deepEqual(await states(), [true, true, false]);
  await click(By.css("[aria-modal] .all input"));
  assert.deepEqual(await states(), [false, false, false]);
  await cancel();
});

test("jeden zápis: tlačítko v okně zápisu", async () => {
  const open = async (name) => {
    await click(By.xpath(`//ul[contains(@class,'people')]//button[@data-id][contains(., ${JSON.stringify(name)})]`));
    // jinak se klikne na zápis předchozí osoby
    await el(containing(name, "h1"));
    await click(By.css("button.open"));
    await el(containing("Zápis z pramene", "h2"));
  };
  const one = byText("Nechat jen výřez", "button");
  const save = async () => {
    await press("Uložit");
    await gone(By.css("[aria-modal]"));
  };
  // výřez u zápisu je: strana odejde
  await open("Výřezový");
  await el(containing("Fotka 1 / 2", "p"));
  await click(one);
  await gone(containing("Fotka 1 / 2", "p"));
  await gone(one);
  await save();
  // jen strana s rámečkem: výřez se vystřihne
  await open("Rámečkový");
  await el(byText("Zrušit rámeček", "button"));
  await shot("zapis.png");
  await click(one);
  await gone(byText("Zrušit rámeček", "button"));
  await gone(one);
  await save();
  // strana bez rámečku tlačítko nemá
  await open("Stránkový");
  await el(byText("Zvětšit", "button"));
  assert.equal((await driver.findElements(one)).length, 0);
  await press("Zrušit");
  await gone(By.css("[aria-modal]"));

  await openWindow();
  await el(containing("Není jisté, co je výřez (1)", "h3"));
  assert.deepEqual(await states(), [false]);
  await cancel();
});
