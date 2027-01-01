// Přehledy, kontroly a nástroje nad celým rodokmenem.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { By, Key, click, driver, el, menu } from "../../e2e/helpers.mjs";
import { inTop, openEvent } from "../../e2e/records.mjs";
import { data } from "../lang.mjs";
import { HOME, blur, closeAll, create, file, go, invoke, js, keys, label, line, load, mb, opened, place, poke, put, resize, scan, shot, wait } from "./kit.mjs";
import { addTree, gedcom } from "./trees.mjs";

const M = (x) => `//*[@aria-modal]//${x}`;
const open = () => load("Dvořákovi", { tree: "Rozrostlí" });

/** Druhý rodokmen se třemi společnými osobami a pěti novými. */
addTree("Šimkovi", `
I1 Jan /Šimek/ | SEX M | BIRT = 1860, Třebíč | DEAT = 4 MAR 1926, Třebíč | FAMS F1
I2 Božena /Šimková/Kubátová/ | SEX F | BIRT = 1863 | DEAT = 1940, Třebíč | FAMS F1 | FAMC F3
I3 Marie /Šimková/ | SEX F | BIRT = 2 FEB 1889, Třebíč | DEAT = 1962, Dačice | FAMC F1
I4 Alois /Šimek/ | SEX M | BIRT = 5 JUN 1892, Třebíč | DEAT = 1956 | FAMC F1 | FAMS F2
I5 Emilie /Šimková/Tesařová/ | SEX F | BIRT = 1896 | DEAT = 1971 | FAMS F2
I6 Zdeněk /Šimek/ | SEX M | BIRT = 1921 | DEAT = 1990 | FAMC F2
I7 Hedvika /Šimková/ | SEX F | BIRT = 1895 | DEAT = 1896 | FAMC F1
I8 Pavel /Kubát/ | SEX M | BIRT = 1830 | DEAT = 1899 | FAMS F3
F1 HUSB I1 | WIFE I2 | CHIL I3 | CHIL I4 | CHIL I7 | MARR Y
F2 HUSB I4 | WIFE I5 | CHIL I6 | MARR = 1920
F3 HUSB I8 | CHIL I2
`);
/** Osoby bez dat, ze kterých program pozná, že už nežijí. */
addTree("Zkušební", `
I1 Josef /Zkušební/ | SEX M | BIRT = 3 MAY 1871 | DEAT = 1940 | FAMC F1
I2 Jan /Zkušební/ | SEX M | FAMS F1 | FAMC F2
I3 Marie /Zkušební/ | SEX F | FAMS F1
I4 Kateřina /Zkušební/ | SEX F | FAMS F2
F1 HUSB I2 | WIFE I3 | CHIL I1
F2 WIFE I4 | CHIL I2
`);
/** Poznámky a totéž z druhého souboru, doplněné. */
addTree("Bořkovi", `
I1 Josef /Bořek/ | SEX M | BIRT = 1789, Bořkov | REFN 1 | NOTE Sedlák v Bořkově č. 12.
I2 Anna /Bořková/ | SEX F | BIRT = 1795, Bořkov | DEAT = 1841, Hlavňov | REFN 2 | NOTE Kmotra u Václava Nováka.¶Zemřela na souchotiny.
`);
addTree("doplnění", `
I1 Josef /Bořek/ | SEX M | BIRT = 1789, Bořkov | REFN 1 | NOTE Po otci převzal grunt v Bořkově roku 1789.
I2 Anna /Bořková/ | SEX F | BIRT = 1795, Bořkov | DEAT = 1841, Hlavňov | REFN 2 | NOTE Zemřela na souchotiny, pohřbena v Hlavňově.
`);
/** Vlastní údaj „Pokřtil“, který patří ke křtu. */
addTree("Pokřtil", (trees) => {
  const priests = { I1: "P. Antonín Hála", I2: "P. Josef Mareš", I3: "P. Antonín Hála", I4: "P. Václav Kubát", I5: "P. Josef Mareš", I6: "P. Tomáš Bílek" };
  return trees.Dvořákovi.replace(/^(I\d+) .*/gm, (l, id) => (priests[id] ? `${l} | FACT Pokřtil~${priests[id]}` : l));
});
/** „mlynář“ v povolání i v poznámkách. */
addTree("Mlynář", (trees) => {
  const notes = { I1: "Vyrůstal u strýce, který byl mlynář v Polné.", I9: "Podle kroniky školy bydlel mlynář Veselý ve vedlejším domě." };
  return trees.Rozrostlí.replace(/^(I\d+) .*/gm, (l, id) => (notes[id] ? `${l} | NOTE ${notes[id]}` : l));
});
/** Svatby s fotkami zápisů, které nahradí soubor s opravami. */
const weddings = (photos) => {
  const marriage = (n, [man, wife], page, images) => `0 @m${n}@ INDI\n1 NAME ${man}\n1 SEX M\n1 DEAT Y\n0 @w${n}@ INDI\n1 NAME ${wife}\n1 SEX F\n1 DEAT Y
0 @f${n}@ FAM\n1 HUSB @m${n}@\n1 WIFE @w${n}@\n1 MARR\n2 DATE 183${n}\n2 SOUR @s@\n3 PAGE ${page}\n3 _UID r${n}${images.map((i) => `\n3 OBJE @${i}@`).join("")}`;
  const image = (id, title) => `0 @${id}@ OBJE\n1 FILE ${photos}/${id}.jpg\n2 FORM jpg\n2 TITL ${data(title)}\n1 _UID ${id}-1`;
  return ["0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8", marriage(1, ["Jan /Novák/", "Marie /Svobodová/"], "fol. 57", ["p57", "c57"]),
    marriage(2, ["Petr /Dvořák/", "Anna /Malá/"], `fol. 57, ${data("dole")}`, ["p57"]), marriage(3, ["Josef /Veselý/", "Kateřina /Černá/"], "fol. 61", ["p61"]),
    image("p57", "Tábor O, fol. 57, celá strana"), image("p61", "Tábor O, fol. 61, celá strana"), image("c57", "Tábor O, fol. 57, výřez"),
    `0 @s@ SOUR\n1 TITL ${data("Matrika oddaných Tábor 1820–1845")}\n0 TRLR\n`].join("\n");
};

/** Zavře okno a nechá jen hlavní okno programu. */
const done = async () => {
  await closeAll();
  await wait(300);
};
const towns = async (on) => {
  const c = await el(By.css("input[data-option='by-town']"));
  if ((await c.isSelected()) !== on) await c.click();
  await wait(500);
};
const merge = async (from) => {
  await js("window.__mergePick = arguments[0]", from);
  await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
  await opened(2500);
};
/** Okno Statistika otevřené na záložce `tab`. */
const stats = async (tab) => {
  await done();
  await js("localStorage.setItem('statsTab', arguments[0])", tab);
  await menu("Přehledy", "Statistika");
  await opened(1300);
};
/** Levý panel od záhlaví po spodek prvku `last`, bez prázdného místa pod ním. */
const panelTo = async (last) => {
  const [panel, end] = [await place("[data-panel]"), await place(last)];
  return { ...panel, h: end.y + end.h + 14 - panel.y };
};
/** Kousek okna od nadpisu `h3` po konec `until` (výraz nad nadpisem h). */
const part = (title, until) =>
  js(`const h = [...document.querySelectorAll('[aria-modal] h3')].find((h) => h.textContent.trim() === arguments[0]); h.scrollIntoView({ block: 'start' });
      const a = h.getBoundingClientRect(), b = (${until}).getBoundingClientRect(); return { x: a.x - 8, y: a.y - 8, w: a.width + 16, h: b.bottom - a.y + 16 }`, label(title));

export default {
  async "skupiny+hromadne"() {
    await open();
    await menu("Rodokmen", "Skupiny…");
    await opened();
    for (const n of ["Horákovi z Jihlavy", "Rod z Telče"]) {
      await (await inTop(By.css('input[aria-label="Název nové skupiny"]'))).sendKeys(data(n));
      await mb("Vytvořit");
      await wait(500);
    }
    await (await inTop(By.css('input[aria-label="Začátek příjmení"]'))).sendKeys("Dvořák");
    await mb("+ přidat");
    await wait(900);
    await blur();
    await shot("skupiny", "[aria-modal]", [
      { q: [M("input[@aria-label='Název nové skupiny']"), M("button[normalize-space(.)='Vytvořit']")], all: true, n: 1, right: true, pad: 4 },
      { q: M("details[.//summary[contains(.,'Naplnit')]]"), n: 2, right: true, pad: 2 },
      { q: [M("input[@aria-label='Hledat osobu']"), M("label[contains(.,'jen členové')]")], all: true, n: 3, right: true, pad: 4 },
    ]);
    await done();
    await menu("Úpravy", "Hromadné úpravy…");
    await opened();
    await mb("Zrušit výběr");
    await (await inTop(By.xpath(`.//select[@aria-label='Skupina']/option[contains(.,${JSON.stringify(data("Rod z Telče"))})]`))).click();
    await mb("přidat");
    await (await inTop(By.xpath(".//option[normalize-space(.)='Vyznání']"))).click();
    await (await inTop(By.css('input[aria-label="Vyplnit text"]'))).sendKeys(data("římskokatolické"));
    await wait(500);
    await shot("hromadne");
  },
  async "duplicity+duplicity-porovnat"() {
    await open();
    await menu("Kontrola", "Možné duplicity…");
    await opened(1800);
    await shot("duplicity", await panelTo("//button[normalize-space(.)='Porovnat a sloučit…']"));
    await click(By.xpath("(//button[normalize-space(.)='Porovnat a sloučit…'])[1]"));
    await opened(1200);
    await resize(1440, 740);
    await shot("duplicity-porovnat", "[data-panel]");
    await resize();
  },
  async "spojeni+spojeni-udaje"() {
    await open();
    await create("Šimkovi", "Šimkovi", os.tmpdir());
    await load("Dvořákovi", { tree: "Rozrostlí" });
    await merge(path.join(os.tmpdir(), "Šimkovi.atavia"));
    await shot("spojeni", "[aria-modal]", [
      { q: `(${M("button[contains(.,'(8)')]")})[1]/..`, n: 1, right: true, pad: 3 },
      { q: `(${M("table//tr[td]")})[1]`, n: 2, right: true, pad: 1 },
      { q: `(${M("table//tr[td]")})[4]`, n: 3, right: true, pad: 1 },
    ]);
    await mb("Pokračovat");
    await wait(1300);
    await shot("spojeni-udaje");
  },
  async "mista"() {
    await open();
    await go("Dvořák", "Petr");
    await menu("Rodokmen", "Správa míst…");
    await opened(1200);
    await towns(false);
    await poke(By.xpath(M("button[starts-with(normalize-space(.),'Telč č.p. 17')]")));
    await wait(1200);
    await shot("mista", "[aria-modal]", [
      { q: M("div[contains(@class,'card')][@role='group']"), n: 1, pad: 4 },
      { q: `(${M("div[contains(@class,'card')][@role='group']//label")})[last()]`, n: 2, pad: 2 },
      { q: M("button[contains(.,'Najít přesně dům č.')]"), n: 3, pad: 2 },
      { q: M("button[starts-with(normalize-space(.),'Doplnit souřadnice')]"), n: 4, pad: 3 },
    ]);
  },
  async "mista-obce+mista-sloucit+mista-souradnice"() {
    await open();
    await menu("Rodokmen", "Správa míst…");
    await opened(1200);
    await towns(false);
    await poke(By.xpath(M("button[.//span[contains(@class,'name')][normalize-space(.)='Telč']]")));
    await wait(700);
    await click(By.xpath(M("button[starts-with(normalize-space(.),'Sloučit')]")));
    await wait(700);
    await shot("mista-sloucit");
    await click(By.xpath(M("button[starts-with(normalize-space(.),'Doplnit souřadnice')]")));
    await wait(2000);
    await shot("mista-souradnice");
    await done();
    await menu("Rodokmen", "Správa míst…");
    await opened(900);
    await towns(true);
    await poke(By.xpath("//li[contains(@class,'town')][contains(.,'Telč')]//button[contains(@class,'rename')]"));
    await wait(600);
    await put(await js("return [...document.querySelectorAll('[aria-modal] input')].find((i) => i.value === 'Telč')"), "Telč na Moravě");
    await wait(900);
    await shot("mista-obce");
  },
  async "statistika"() {
    await load("Dvořákovi", { tree: "Statistika" });
    await go("Dvořák", "Petr");
    await stats("overview");
    await shot("statistika");
    await shot("statistika-svatby", await part("Svatby a rodiče", "h.nextElementSibling.tBodies[1] ?? h.nextElementSibling"));
    await js("document.querySelector('.mortality details').open = true; document.querySelector('.mortality').scrollIntoView({ block: 'start' })");
    await wait(300);
    await shot("statistika-umrtnost", ".mortality", [], 8);
    await js("const b = document.querySelector('[aria-modal] .mortality'); let e = b; while (e && e.scrollHeight <= e.clientHeight + 2) e = e.parentElement; e.scrollTop = e.scrollHeight");
    await wait(400);
    await shot("statistika-graf");
    await stats("overview");
    await mb("Kalendář roku");
    await wait(700);
    await js("[...document.querySelectorAll('[aria-modal] button.day')].sort((a, b) => b.textContent - a.textContent)[0].click()");
    await wait(400);
    await shot("statistika-rok");
    await done();
    await menu("Přehledy", "Statistika");
    await opened(900);
    await mb("Zaplněnost vývodu");
    await wait(600);
    await shot("statistika-vyvod");
  },
  async "co-chybi"() {
    await load("Dvořákovi", { tree: "Rozrostlí" });
    await go("Dvořák", "Petr");
    await menu("Kontrola", "Co mi chybí");
    await wait(1800);
    await shot("co-chybi", "[aria-modal], [data-panel]");
  },
  async "seznam-po-generacich"() {
    await load("Dvořákovi");
    await go("Dvořák", "Petr");
    await menu("Přehledy", "Seznam osob po generacích");
    await opened(900);
    await (await inTop(By.xpath("(.//input[@type='search' or not(@type) or @type='text'])[1]"))).sendKeys("telč");
    await wait(900);
    await shot("seznam-po-generacich");
  },
  async "casova-osa"() {
    await load("Dvořákovi", { tree: "Rozrostlí" });
    await go("Dvořák", "Jindřich");
    await menu("Přehledy", "Časová osa…");
    await opened(1800);
    await shot("casova-osa", "[aria-modal]", [
      { q: `(${M("select")})[1]`, n: 1, pad: 3 },
      { q: [M("button[normalize-space(.)='−']"), M("button[normalize-space(.)='+']")], all: true, n: 2, pad: 3 },
      { q: M("button[starts-with(normalize-space(.),'Události')]"), n: 3, pad: 3 },
      { q: M("button[starts-with(normalize-space(.),'PDF')]"), n: 4, pad: 3 },
    ]);
  },
  async "historie+info+zalohy"() {
    await load("Dvořákovi", { tree: "Rozrostlí" });
    await go("Dvořák", "Jindřich");
    // úprava osoby: přesnější datum narození, u první i místo
    const edit = async (surname, given, date, place) => {
      await go(surname, given);
      await openEvent("Narození");
      const field = (css) => el(By.css(`.card-editor .events ${css}`));
      const when = await field("input.date");
      await js("arguments[0].focus(); arguments[0].select()", when);
      await when.sendKeys(date, Key.TAB);
      if (place) {
        const where = await field(`input[placeholder="${label("Místo")}"]`);
        await js("arguments[0].focus(); arguments[0].select()", where);
        await where.sendKeys(place, Key.TAB);
      }
      await blur();
      await wait(1500);
    };
    await edit("Dvořák", "Jindřich", "13.3.1885", "Telč č. 21");
    await edit("Beneš", "Anna", "3.5.1856");
    await resize(1440, 660);
    await menu("Rodokmen", "Historie a zálohy…");
    await opened(700);
    await (await el(By.xpath("(//*[@aria-modal]//button[contains(.,'Jindřich')])[1]"))).click();
    await wait(600);
    await shot("historie");
    await resize();
    await click(By.css('[aria-modal] [data-tab="backups"]'));
    await wait(1200);
    await shot("zalohy");
    await closeAll();
    await menu("Rodokmen", "Údaje o rodokmenu");
    await opened(900);
    const fields = await js("return [...document.querySelectorAll('.tree-info form input')]");
    for (const [i, text] of ["Dvořákovi z Telče", "Věra Dvořáková", "2024"].entries()) await put(fields[i], text);
    await blur();
    await wait(800);
    await shot("info");
  },
  async "heslo"() {
    await load("Dvořákovi");
    await menu("Rodokmen", "Heslo k rodokmenu…");
    await opened();
    await blur();
    await shot("heslo");
  },
  async "prevod-udaje"() {
    await load("Dvořákovi", { tree: "Pokřtil" });
    await menu("Rodokmen", "Názvy vlastních údajů");
    await opened();
    await mb("Převést na…");
    await opened(700);
    await shot("prevod-udaje", "(//*[@aria-modal])[last()]");
  },
  async "asi-uz-nezije"() {
    await load("Zkušební");
    await menu("Kontrola", "Kontrola rodokmenu…");
    await opened(1500);
    await shot("asi-uz-nezije", await panelTo("(//*[@data-panel]//p)[last()]"));
  },
  async "gedcom-poznamky"() {
    await load("Bořkovi");
    const more = path.join(os.tmpdir(), `${data("doplnění")}.ged`);
    writeFileSync(more, gedcom("doplnění"));
    await merge(more);
    await mb("Pokračovat");
    await wait(1300);
    await shot("gedcom-poznamky");
  },
  async "snimky-importem"() {
    const photos = os.tmpdir();
    for (const [name, options] of [["p57", { width: 2300 }], ["p61", { width: 2300, shade: 0.06 }], ["c57", { area: line(2), width: 460 }], ["c57-better", { area: line(2), width: 1400 }]])
      await scan(`${name}.jpg`, options);
    const [ged, changes] = [path.join(photos, "Tábor.ged"), path.join(photos, `${data("opravy")}.ged`)];
    writeFileSync(ged, weddings(photos));
    await invoke("close_tree").catch(() => {});
    mkdirSync(HOME, { recursive: true });
    rmSync(file("Tábor"), { force: true });
    await invoke("gedcom_import", { path: ged, options: {}, saveTo: file("Tábor") });
    await load("Tábor", { fresh: false });
    // ID zápisů přidělí program při načtení, vyčtou se z exportu
    const exported = path.join(photos, "Tábor-export.ged");
    await invoke("gedcom_export", { path: exported, options: {} });
    const lines = readFileSync(exported, "utf8").split(/\r?\n/);
    const record = (page) => lines.slice(lines.indexOf(`3 PAGE ${page}`)).find((l) => l.startsWith("3 _UID ")).slice(7);
    writeFileSync(changes, `0 HEAD\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8
0 _REMOVE\n1 _IMAGE p57-1\n2 _FROM ${record("fol. 57")}\n0 _REMOVE\n1 _IMAGE p61-1\n2 _FROM ${record("fol. 61")}\n0 _REPLACE\n1 _IMAGE c57-1\n2 FILE ${photos}/c57-better.jpg\n0 TRLR\n`);
    await merge(changes);
    if (!(await driver.findElements(By.xpath(M("*[contains(.,'Snímky k odebrání a výměně')]")))).length) await mb("Pokračovat");
    await wait(1200);
    await click(By.xpath(M("label[contains(.,'Vybrat vše')]")));
    await wait(500);
    await shot("snimky-importem");
  },
  async "rychly-skok-udaje"() {
    await load("Dvořákovi", { tree: "Mlynář" });
    await click(By.css("header button.find"));
    await keys(data("mlynář"));
    await wait(1600);
    await shot("rychly-skok-udaje", ".jump");
  },
};
