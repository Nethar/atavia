// Exporty, web, video, dotazník, fotky a tisk.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { By, byText, cardMore, click, containing, driver, el, menu } from "../../e2e/helpers.mjs";
import { inTop } from "../../e2e/records.mjs";
import { data, LANG } from "../lang.mjs";
import { draw, group, house, portrait, wedding } from "./drawing.mjs";
import { blur, closeAll, go, invoke, js, line, load, mb, opened, OUT, put, resize, scan, shot, store, wait } from "./kit.mjs";
import { addTree } from "./trees.mjs";

const TMP = (name) => path.join(os.tmpdir(), name);
const open = () => load("Dvořákovi", { tree: "Rozrostlí" });
const M = (x) => `//*[@aria-modal]//${x}`;
/** Fotky rodiny: soubor, rok, název, komu patří a jak se kreslí. */
const ALBUM = [
  ["svatba83.jpg", 1883, "Svatba Josefa a Anny", ["I3", "I4"], () => wedding()],
  ["dum90.jpg", 1890, "Dům v Telči", ["I3"], () => house("gray")],
  ["josef95.jpg", 1895, "Josef Dvořák v neděli", ["I3"], () => portrait({ hair: 1, old: true })],
  ["uniforma15.jpg", 1915, "Jindřich v uniformě", ["I1"], () => portrait({ hair: 3, tone: "gray" })],
  ["rodina21.jpg", 1921, "Rodina na dvoře", ["I1", "I2", "I9", "I10", "I11", "I3", "I4"], () => group([[0, 1], [1, 0], [0, 0, 0.5, 48], [1, 1, 0.48, 48], [0, 2, 0.55, 44], [0, 3, 0.3], [1, 2]])],
  ["dum30.jpg", 1930, "Dům prarodičů v Telči", ["I9"], () => house(), "Dům na náměstí, kde žili Josef a Anna Dvořákovi."],
  ["svatba37.jpg", 1937, "Svatební fotografie", ["I9", "I12"], () => wedding("gray")],
  ["deti48.jpg", 1948, "S dětmi na zahradě", ["I9", "I12", "I13", "I14"], () => group([[0, 0], [1, 1], [0, 2, 0.5, 46], [1, 0, 0.55, 42]], "gray")],
  ["jaroslav55.jpg", 1955, "Jaroslav Dvořák", ["I9"], () => portrait({ tone: "gray", hair: 1 })],
  ["sraz68.jpg", 1968, "Sraz rodiny", ["I9", "I10", "I13", "I14", "I12"], () => group([[1, 2], [0, 0], [0, 1], [1, 0], [0, 3], [1, 1]], "color")],
];
const PAPERS = [
  ["oddaci83.jpg", 1883, "Oddací zápis", ["I3", "I4"], { shade: 0.08 }],
  ["narozeni85.jpg", 1885, "Narození Jindřicha", ["I1"], {}],
  ["oddaci08.jpg", 1908, "Oddací list rodičů", ["I1", "I2", "I9"], { area: [1200, 0, 1200, 1596], shade: 0.04 }],
];
const PORTRAITS = { I1: [0, 1], I2: [1, 0], I3: [0, 3, true], I4: [1, 1, true], I9: [0, 0], I10: [1, 0], I11: [0, 2], I12: [1, 1], I13: [0, 1], I14: [1, 0], I50: [0, 0], I51: [1, 2], I52: [0, 2], I53: [1, 1], I54: [1, 2], I55: [1, 0] };
const photos = (id) => [
  ...(PORTRAITS[id] ? [`PHOTO portrét:tvar${id}.jpg Portrét`] : []),
  ...ALBUM.filter((a) => a[3].includes(id)).map(([f, y, t, , , note]) => `PHOTO ${f} ${y} ${t}${note ? ` // ${note}` : ""}`),
  ...PAPERS.filter((a) => a[3].includes(id)).map(([f, y, t]) => `PHOTO listina:${f} ${y} ${t}`),
];
/** Dvořákovi i s mladší generací, portréty a fotkami. */
addTree("Album", (trees) => {
  const younger = `
I50 Tomáš /Dvořák/ | SEX M | BIRT = 14 MAR 1971, Jihlava | FAMC F50 | FAMS F51
I51 Marta /Dvořáková/Vlčková/ | SEX F | BIRT = 1944, Jihlava | FAMS F50
I52 Adam /Dvořák/ | SEX M | BIRT = 2002, Brno | FAMC F51
I53 Klára /Dvořáková/ | SEX F | BIRT = 2005, Brno | FAMC F51
I54 Lucie /Dvořáková/Marková/ | SEX F | BIRT = 1974, Brno | FAMS F51
I55 Kateřina /Dvořáková/ | SEX F | BIRT = 1975, Jihlava | FAMC F50
F50 HUSB I13 | WIFE I51 | CHIL I50 | CHIL I55 | MARR = 1969, Jihlava
F51 HUSB I50 | WIFE I54 | CHIL I52 | CHIL I53 | MARR = 2000, Brno
`;
  const text = "Jindřich, syn Josefa Dvořáka, rolníka v Telči č. 17, a Anny, dcery Václava Beneše, mlynáře v Mrákotíně";
  return (trees.Dvořákovi + younger)
    .replace(/^(I\d+) .*/gm, (l, id) => [l, ...photos(id)].join(" | "))
    .replace(/^(I13 .*)$/m, "$1 | FAMS F50")
    .replace(/^(I9 .*?BAPM|I9 .*?)( \| OCCU)/m, "$1 | BAPM = 12 MAY 1910, Telč$2")
    .replace(/^(I1 .*?BIRT = [^|]*?) \|/m, `$1 ^S20 75 : ${text} #zapis75.jpg Zápis o narození |`) + "S20 TITL Matrika N Telč 1880–1890\n";
});
async function album(settings = {}) {
  for (const [name, , , , picture] of ALBUM) await draw(name, picture());
  for (const [name, , , , how] of PAPERS) await scan(name, { ...how, width: 1200 });
  for (const [id, [woman, hair, old]] of Object.entries(PORTRAITS)) await draw(`tvar${id}.jpg`, portrait({ woman: !!woman, hair, old }));
  await scan("zapis75.jpg", { area: line(3), width: 1800 });
  await load("Dvořákovi", { tree: "Album", settings });
}

/** Stránku na disku vyfotí v prohlížeči; `steps(page)` ji připraví a vrátí případný výřez. */
async function browser(name, file, { hash = "", width = 1100, height = 720 } = {}, steps = async () => {}) {
  const { chromium } = createRequire(import.meta.url)("playwright");
  const b = await chromium.launch({ args: ["--no-sandbox"] });
  try {
    const page = await b.newPage({ viewport: { width, height }, deviceScaleFactor: 2, locale: LANG });
    await page.goto(pathToFileURL(file).href + hash);
    await wait(900);
    const clip = (await steps(page)) ?? { x: 0, y: 0, width, height };
    await page.screenshot({ path: path.join(OUT, `${name}.png`), clip, fullPage: clip.y + clip.height > height });
    writeFileSync(path.join(OUT, `${name}.json`), JSON.stringify({ rect: [0, 0, clip.width, clip.height] }));
  } finally {
    await b.close();
  }
}
const webWindow = async () => {
  await menu("Tisk a export", "Webové stránky…");
  await opened(900);
};
/** Uloží web jako jeden soubor a vrátí cestu k němu. */
async function saveWeb(name) {
  const file = TMP(`${name}.html`);
  rmSync(file, { force: true });
  await js("window.__webSave = arguments[0]", file);
  await mb("Uložit…");
  await wait(400);
  await click(By.xpath('//button[@role="menuitem"][normalize-space(.)="Jeden soubor k poslání…"]'));
  for (let i = 0; i < 60; i++) {
    await wait(500);
    try {
      if (readFileSync(file).length) return file;
    } catch {
      // ještě se ukládá
    }
  }
  throw new Error("web se neuložil");
}

export default {
  async "gedcom+tabulka+kniha"() {
    await open();
    await menu("Rodokmen", "Skupiny…");
    await opened();
    for (const n of ["Rod z Telče", "Horákovi z Jihlavy"]) {
      await (await inTop(By.css('input[aria-label="Název nové skupiny"]'))).sendKeys(data(n));
      await mb("Vytvořit");
      await wait(500);
    }
    await closeAll();
    await menu("Tisk a export", "GEDCOM…");
    await opened(900);
    await (await inTop(By.xpath("(.//input[@type='checkbox'])[1]"))).click();
    await shot("gedcom");
    await closeAll();
    await menu("Tisk a export", "Tabulka (Excel, CSV)…");
    await opened(1200);
    await shot("tabulka");
    await closeAll();
    await go("Dvořák", "Jaroslav");
    await menu("Tisk a export", "Kniha rodu (PDF)…");
    await opened(1200);
    await click(By.xpath(M("label[normalize-space(.)='Předci i potomci']")));
    await wait(2500);
    await blur();
    await shot("kniha");
  },
  async "web+web-vzhled+web-ulozit+web-heslo"() {
    await open();
    await go("Dvořák", "Petr");
    await webWindow();
    await wait(600);
    await shot("web");
    await mb("Vzhled");
    await wait(1200);
    await shot("web-vzhled");
    await mb("Soukromí");
    await wait(500);
    await mb("Uložit…");
    await wait(500);
    await shot("web-ulozit");
    await mb("Soukromí");
    await click(By.css('[data-option="protect"]'));
    await wait(300);
    await (await inTop(By.css('input[name="web-password"]'))).sendKeys(data("čtyři modré konvalinky"));
    await wait(600);
    await shot("web-heslo");
    await browser("web-heslo-navsteva", await saveWeb("web-heslo"), { width: 520, height: 420 });
  },
  async "web-osoba+web-mobil+web-snimky+web-strom-mobil"() {
    await album();
    await go("Dvořák", "Petr");
    await webWindow();
    // okno si pamatuje záložku i zaheslování z předchozího webu
    await mb("Soukromí");
    const lock = await el(By.css('[data-option="protect"]'));
    if (await lock.isSelected()) await lock.click();
    await mb("Obsah");
    await wait(300);
    await put(await inTop(By.xpath("(.//input[not(@type)])[1]")), data("Rodokmen Dvořákových"));
    await click(By.css('[data-option="scans"]'));
    await wait(600);
    const file = await saveWeb("web");
    const person = async (page, name) => {
      const id = await page.evaluate((n) => [...document.querySelectorAll("section[id^='osoba-'], article[id^='osoba-'], [id^='osoba-']")].find((e) => e.querySelector("h1, h2")?.textContent.includes(n))?.id, name);
      await page.evaluate((h) => (location.hash = h), id);
      await wait(900);
      await page.evaluate(() => scrollTo(0, 0));
      await wait(300);
    };
    await browser("web-osoba", file, { width: 1100, height: 720 }, (page) => person(page, "Jaroslav"));
    await browser("web-mobil", file, { width: 390, height: 720 }, (page) => person(page, "Jaroslav"));
    await browser("web-snimky", file, { width: 820, height: 900 }, async (page) => {
      await person(page, "Jindřich");
      const box = await page.evaluate(() => {
        const r = [...document.querySelectorAll(".card.scans, section.scans")].find((e) => e.getBoundingClientRect().height)?.getBoundingClientRect();
        return { x: r.x, y: r.y + scrollY, width: r.width, height: r.height };
      });
      return box;
    });
    await browser("web-strom-mobil", file, { width: 390, height: 720, hash: "#strom" }, async (page) => {
      await person(page, "Tomáš");
      await page.click(".dock .to-tree");
      await wait(1200);
    });
  },
  async "video"() {
    await open();
    await store({ "atavia.video": JSON.stringify({ output: "video", concept: "growth" }) });
    await go("Dvořák", "Jindřich");
    await cardMore("Video a obrázky…");
    await opened(6500);
    await shot("video", "[aria-modal]", [
      { q: "[aria-modal] fieldset", n: 1 },
      { q: `(${M("select")})[1]`, n: 2 },
      { q: M("button[starts-with(normalize-space(.),'Uložit video')]"), n: 3 },
    ]);
  },
  async "video-fotky"() {
    await album({ "atavia.video": JSON.stringify({ output: "video", concept: "life" }) });
    await go("Dvořák", "Jaroslav");
    await cardMore("Video a obrázky…");
    await opened(1500);
    await mb("Vybrat…");
    await opened(1200);
    await shot("video-fotky", "[aria-label='Fotky do videa']");
  },
  async "dotaznik-okno+dotaznik-pribuzny+dotaznik-odeslat+dotaznik-odpovedi"() {
    await open();
    await go("Dvořák", "Jindřich");
    await menu("Tisk a export", "Dotazník pro příbuzné…");
    await opened(700);
    const inputs = await driver.findElements(By.xpath(M("input[not(@type) or @type='text' or @type='email']")));
    await put(inputs[0], "Petr Dvořák");
    await put(inputs[1], "petr@example.com");
    await wait(500);
    await shot("dotaznik-okno");
    const file = TMP("dotaznik.html");
    await js("window.__questionnaireSave = arguments[0]", file);
    await mb("Uložit dotazník…");
    await wait(1800);
    /** Vyplní dotazník, jak by ho vyplnila příbuzná. */
    const answer = async (page) => {
      const card = page.locator("article.person[data-id]").filter({ has: page.locator("h2", { hasText: "Ludmila" }) });
      const field = (n) => card.locator("> .grid input").nth(n);
      await field(3).fill(data("učitelka"));
      await field(4).fill("14. 5. 1913");
      await card.locator("> label.wide textarea").fill(data("Učila v Dačicích, hrála na varhany v kostele. Každé léto k nám jezdila do Telče."));
      await card.locator("> .buttons button").last().click();
      const added = page.locator("article.person.new");
      await added.locator("select").first().selectOption("M");
      const grid = added.locator("> .grid input");
      for (const [i, text] of ["Otakar", "Svoboda"].entries()) await grid.nth(i).fill(text);
      const birth = (await grid.count()) - 4;
      await grid.nth(birth - 1).fill(data("řídící učitel"));
      await grid.nth(birth).fill("1909");
      await grid.nth(birth + 1).fill("Dačice");
      await page.fill("#respondent", "Hana Svobodová");
      await page.evaluate(() => document.activeElement?.blur());
    };
    const around = async (page, locator, pad) => {
      const box = await locator.boundingBox();
      return { x: box.x - pad, y: box.y - pad + (await page.evaluate(() => scrollY)), width: box.width + 2 * pad, height: box.height + 2 * pad };
    };
    await browser("dotaznik-pribuzny", file, { width: 860, height: 900 }, async (page) => {
      await answer(page);
      return around(page, page.locator("article.person[data-id]").filter({ has: page.locator("article.new") }).first(), 0);
    });
    let answers = "";
    await browser("dotaznik-odeslat", file, { width: 860, height: 900 }, async (page) => {
      await answer(page);
      await page.click("#copy");
      await wait(300);
      answers = await page.evaluate(() => document.querySelector("#out").value);
      return around(page, page.locator("section.send"), 0);
    });
    await closeAll();
    await menu("Soubor", "Importovat", "Odpovědi z dotazníku…");
    await opened();
    await put(await inTop(By.css("textarea")), answers);
    await mb("Načíst");
    await wait(900);
    await shot("dotaznik-odpovedi");
  },
  async "zaloha-slozka"() {
    await album();
    await menu("Soubor", "Záloha do složky…");
    await opened();
    const dir = path.join(os.homedir(), "Dokumenty", "Rodokmeny", "Zálohy rodokmenu", "Dvořákovi");
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
    await js("window.__folderExportDir = arguments[0]", dir);
    await mb("Vybrat…");
    await wait(500);
    await mb("Uložit zálohu");
    await el(By.css("[data-testid=folder-export-done]"), 30000);
    await wait(500);
    await blur();
    await shot("zaloha-slozka");
  },
  async "fotky-do-slozky"() {
    await album();
    await menu("Rodokmen", "Fotky a soubory");
    await opened(1000);
    await mb("⋯ Další");
    await click(By.xpath("(//button[normalize-space(.)='Změnit uložení…'])[last()]"));
    await opened();
    await mb("Přesunout do složky…");
    await opened(1000);
    await shot("fotky-do-slozky", "(//*[@aria-modal])[last()]");
  },
  async "vsechny-soubory+fotky+fotka"() {
    await album();
    await menu("Rodokmen", "Fotky a soubory");
    await opened(2200);
    await blur();
    await shot("vsechny-soubory");
    await closeAll();
    await go("Dvořák", "Jaroslav");
    await resize(1240, 900);
    const section = "//h2[contains(.,'Fotky a dokumenty')]/ancestor::section[1]";
    await el(By.xpath(section));
    await wait(1200);
    await js("arguments[0].scrollIntoView({ block: 'center' })", await el(By.xpath(section)));
    await wait(300);
    await shot("fotky", section, [{ q: [`${section}//button[normalize-space(.)='Galerie']`, `${section}//button[normalize-space(.)='+ Vložit…']`, `${section}//button[normalize-space(.)='+ Z rodokmenu…']`], all: true, pad: 4 }], 8);
    await click(By.xpath(`${section}//button[contains(., ${JSON.stringify(data("Dům prarodičů v Telči"))})]`));
    await opened(1200);
    await shot("fotka", "[aria-modal]", [{ q: M("button[normalize-space(.)='+ Přiřadit další osobě']"), n: 1, pad: 3 }]);
  },
  async "tisk"() {
    await open();
    await go("Dvořák", "Jaroslav");
    await menu("Tisk a export", "Tisk stromu…");
    await opened(1500);
    await click(By.xpath(M("label[contains(.,'Na více stránek k slepení')]")));
    await wait(500);
    await put(await inTop(By.xpath("(.//input[@type='number'])[1]")), "80");
    await wait(2000);
    await shot("tisk");
  },
};
