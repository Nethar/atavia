// Prameny: okno Zápis z pramene, výběr a správa pramenů, převod poznámek Matriky.
import { By, byText, click, containing, driver, el, gone, Key, menu } from "../../e2e/helpers.mjs";
import { addRecord, button, fact, field, inTop, newBook, openEvent, pickPhotos, pickSource, press } from "../../e2e/records.mjs";
import { data } from "../lang.mjs";
import { blur, go, js, keys, line, load, mb, opened, place, poke, put, scan, shot, wait } from "./kit.mjs";
import { addTree } from "./trees.mjs";

const TOP = "(//*[@aria-modal])[last()]";
const open = (tree = "Rozrostlí") => load("Dvořákovi", { tree });
/** Zápisy s fotkami: strana s výřezem, strana s rámečkem a dvě strany, u kterých není jasné, co je výřez. */
addTree("Výřezy", `
I1 Jindřich /Dvořák/ | SEX M | DEAT | CHR = 15 MAR 1885 ^S1 fol. 75 #strana75.jpg Telč N, fol. 75, strana [${line(3).join(" ")}] #vyrez75.jpg Telč N, fol. 75, výřez
I2 Josef /Pokorný/ | SEX M | DEAT | CHR = 19 MAR 1852 ^S1 fol. 76 #strana76.jpg Telč N, fol. 76, strana [${line(4).join(" ")}]
I3 Tomáš /Horák/ | SEX M | DEAT | CHR = 5 MAR 1851 ^S1 fol. 74 #strana74.jpg Telč N, fol. 74 #dole74.jpg Telč N, fol. 74, dole
S1 TITL Matrika narozených Telč 1840–1860
`);
/** Snímky u zápisů několika osob rodiny, pro okno Vybrat z rodokmenu. */
addTree("Snímky", (trees) => {
  const add = { I1: ["S11 75", "a", "b"], I2: ["S12 9", "c"], I11: ["S13 140", "d"], I5: ["S14 31", "e", "f"] };
  return trees.Dvořákovi.split("\n").map((l) => {
    const [, id] = /^(I\d+) /.exec(l) ?? [];
    if (!add[id]) return l;
    const [cite, ...photos] = add[id];
    return l.replace(/ \| BIRT = [^|]*?(?= \|)/, (m) => `${m} ^${cite}${photos.map((p) => ` #zapis-${p}.jpg ${p}`).join("")}`);
  }).join("\n") + `
S11 TITL Matrika N Telč 1880–1890, sign. 14205
S12 TITL Matrika N Mrákotín 1880–1899, sign. 9125
S13 TITL Matrika N Telč 1910–1925, sign. 14210
S14 TITL Matrika N Telč 1820–1842, sign. 14198
`;
});

/** Rodina s poznámkami v poli Matriky (volný text). */
addTree("Matriky", (trees) => {
  const notes = {
    I20: ["Narození: Matrika N Jihlava 1880–1888, fol. 112", "otec Vojtěch Horák, tkadlec, č. 12, matka Barbora Malá", "", "Oddán: Matrika O Polná 1900–1912, str. 45"],
    I21: ["Narození: Matrika N Polná 1885–1890, str. 77", "", "O: matrika O Polna 1900-1912, str. 45"],
    I22: ["N: matrika N Jihlava 1845-1855, fol. 31", "", "možná i v soupisu tkalců, zeptat se v muzeu"],
  };
  return trees.Rozrostlí.replace(/^(I\d+) .*/gm, (l, id) => (notes[id] ? `${l} | NOTE Informace o matrikách:¶${notes[id].join("¶")}` : l));
});

/** Otevře nový zápis u události osoby. */
async function record(surname, given, event) {
  await go(surname, given);
  await openEvent(event);
  await addRecord();
}
const photo = async (file) => {
  await pickPhotos(file);
  // první soubor po startu programu se občas ztratí
  if (!(await driver.wait(async () => (await driver.findElements(By.css(".photo > img"))).length, 4000).catch(() => 0))) await pickPhotos(file);
  await el(By.css(".photo > img"));
  await wait(1200);
};
/** Označí na fotce `n`-tý řádek matriky. */
async function mark(n) {
  await mb("▭ Označit zápis");
  await wait(300);
  const r = await js("const r = document.querySelector('.photo > img').getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height }");
  const [x, y, w, h] = line(n);
  const at = (px, py) => ({ x: Math.round(r.x + (px * r.w) / 2400), y: Math.round(r.y + (py * r.h) / 1596), origin: "viewport" });
  await driver.actions().move(at(x, y)).press().move(at(x + w / 2, y + h / 2)).move(at(x + w, y + h)).release().perform();
  await wait(500);
}
const note = async (text) => {
  await mb("+ Přepis nebo poznámka");
  await (await inTop(By.css("textarea"))).sendKeys(data(text));
};
const TEXT = "Jindřich, syn Josefa Dvořáka, rolníka v Telči č. 17, a Anny, dcery Václava Beneše, mlynáře v Mrákotíně";

export default {
  async "zapis-okno"() {
    await open();
    // jeden zápis bez knihy, ať je v okně Prameny i jejich řádek
    await record("Dvořák", "Karel", "Narození");
    await (await inTop(By.css("textarea"))).sendKeys(data("rolník"));
    await press("Uložit");
    await gone(By.css("[aria-modal]"));
    await record("Dvořák", "Jindřich", "Narození");
    await photo(await scan("strana.jpg"));
    await mark(3);
    await (await inTop(By.css("[data-source-picker]"))).click();
    await wait(600);
    await shot("pramen-vyber", [`${TOP}//section[contains(@class,'book')]`, "//div[@role='listbox']"], [], 10);
    await (await inTop(By.css("[data-source-picker]"))).sendKeys("Telč 1885");
    await wait(400);
    await click(By.xpath("//div[@role='listbox']//button[contains(.,'Nová kniha')]"));
    await wait(500);
    const years = await driver.findElements(By.xpath(`${TOP}//input[@type='number']`));
    await put(years[0], "1880");
    await put(years[1], "1890");
    const archive = await field("Archiv");
    if (!(await archive.getAttribute("value"))) await archive.sendKeys("MZA Brno");
    await (await field("Signatura")).sendKeys("14205");
    await wait(600);
    await blur();
    await shot("pramen-novy", TOP);
    await click(By.xpath(`${TOP}//button[contains(@class,'fold')]`));
    await wait(300);
    await (await inTop(By.css("input.page"))).sendKeys("pag. 75");
    await (await fact("Křest")).click();
    await (await inTop(By.xpath(`.//fieldset//label[contains(.,'${data("rolník")}')]/input`))).click();
    await note(TEXT);
    await blur();
    await wait(300);
    await shot("zapis-okno", "[aria-modal]", [
      { q: "//*[@aria-modal]//*[contains(@class,'photo')]", n: 1, pad: 1 },
      { q: "//*[@aria-modal]//section[contains(@class,'book')]", n: 2, pad: 2, right: true },
      { q: "//*[@aria-modal]//div[contains(@class,'two')]", n: 3, pad: 2, right: true },
      { q: "//*[@aria-modal]//fieldset[contains(@class,'facts')]", n: 4, pad: 2, right: true },
    ]);
    await press("Uložit");
    await gone(By.css("[aria-modal]"));
    await wait(1200);
    await blur();
    await shot("zapis-karta", "//div[contains(@class,'card-editor')]//*[@data-record-zone][.//button[normalize-space(.)='+ Pramen']]", [], 12);
    await menu("Rodokmen", "Prameny…");
    await opened(800);
    await click(By.xpath("//*[@aria-modal]//button[contains(.,'1880–1890')]"));
    await wait(700);
    await shot("prameny-okno", "[aria-modal]", [
      { q: "//*[@aria-modal]//input[@type='search']", n: 1, pad: 1 },
      { q: ["//*[@aria-modal]//div[contains(@class,'filters')][1]", "//*[@aria-modal]//div[contains(@class,'filters')][2]"], all: true, n: 2, pad: 3 },
      { q: "//*[@aria-modal]//button[contains(@class,'loose')]", n: 3, pad: 2 },
      { q: "//*[@aria-modal]//li[contains(@class,'record')]", n: 4, pad: 2, right: true },
      { q: ["//*[@aria-modal]//button[normalize-space(.)='Upravit']", "//*[@aria-modal]//button[normalize-space(.)='⋯']"], all: true, n: 5, pad: 4, right: true },
    ]);
  },
  async "zapis-rodny-list"() {
    await open("Dvořákovi");
    await record("Dvořák", "Jindřich", "Narození");
    await photo(new URL("birth-certificate.jpg", import.meta.url).pathname);
    await pickSource("Dokument");
    await wait(400);
    await mb("Rodný list");
    await (await field("Kde je")).sendKeys(data("doma, krabice s fotkami"));
    await (await fact("Křest")).click();
    await blur();
    await shot("zapis-rodny-list", "[aria-modal]", [
      { q: "//*[@aria-modal]//section[contains(@class,'book')]//div[contains(@class,'source')]", n: 1, pad: 2, right: true },
      { q: "//*[@aria-modal]//div[contains(@class,'chips')]", n: 2, pad: 3, right: true },
      { q: "//*[@aria-modal]//fieldset[contains(@class,'facts')]", n: 3, pad: 2, right: true },
    ]);
  },
  async "zapis-text"() {
    await open("Dvořákovi");
    await record("Dvořák", "Karel", "Narození");
    await (await inTop(By.css("textarea"))).sendKeys(data("Podle vyprávění babičky Marie se narodil o velké povodni, porodní bába přišla až ráno."));
    await blur();
    await wait(300);
    await shot("zapis-text");
  },
  async "zapis-dve-fotky"() {
    await open("Dvořákovi");
    await record("Dvořák", "Karel", "Narození");
    await photo(await scan("strana.jpg"));
    await photo(new URL("birth-certificate.jpg", import.meta.url).pathname);
    await wait(800);
    await blur();
    await shot("zapis-dve-fotky");
  },
  async "snimek-z-archivu"() {
    await open("Dvořákovi");
    await record("Dvořák", "Jaroslav", "Narození");
    await photo(await scan("zao165_inv_c_9942_sign_pr_viii_18_1860_1904_n_rokytnice_0141.jpg"));
    await wait(800);
    await shot("snimek-z-archivu", "//*[@aria-modal]//div[contains(@class,'layout')]", [], 10);
  },
  async "ramecek-uprava"() {
    for (const [name, n, shade] of [["strana75.jpg", 3, 0], ["strana76.jpg", 4, 0.06], ["strana74.jpg", 1, 0.12]]) void n, await scan(name, { shade });
    await scan("vyrez75.jpg", { area: line(3) });
    await scan("dole74.jpg", { area: [0, 800, 2400, 796], shade: 0.12 });
    await load("Výřezy");
    await go("Pokorný", "Josef");
    await openEvent("Křest");
    await wait(600);
    await poke(By.css("button.open"));
    await opened(1200);
    await shot("ramecek-uprava");
    const [image, add] = [await place(".photo"), await place("//button[normalize-space(.)='+ Přepis nebo poznámka']")];
    await shot("nechat-jen-vyrez", { x: image.x - 8, y: image.y - 30, w: image.w + 16, h: add.y + add.h + 40 - image.y });
    await mb("Zrušit");
    await wait(500);
    await menu("Rodokmen", "Fotky a soubory");
    await opened(800);
    await mb("⋯ Další");
    await click(By.xpath("(//button[normalize-space(.)='Nechat jen výřezy…'])[last()]"));
    await opened(1200);
    await shot("nechat-jen-vyrezy", TOP);
  },
  async "vyber-z-rodokmenu"() {
    const files = { a: { area: line(3) }, b: {}, c: { shade: 0.08 }, d: { area: line(5) }, e: { area: line(1), shade: 0.1 }, f: { shade: 0.16 } };
    for (const [n, how] of Object.entries(files)) await scan(`zapis-${n}.jpg`, { ...how, width: how.area ? 2230 : 1600 });
    await load("Dvořákovi", { tree: "Snímky" });
    await record("Dvořák", "Jindřich", "Křest");
    await mb("vybrat z rodokmenu…");
    await opened(1000);
    await (await inTop(By.xpath(".//button[@role='tab'][2]"))).click();
    await wait(2000);
    await blur();
    await shot("vyber-z-rodokmenu", TOP);
  },
  async "vyplnit-z-archivu"() {
    await open("Dvořákovi");
    await menu("Rodokmen", "Prameny…");
    await opened();
    await click(By.xpath("//*[@aria-modal]//button[contains(normalize-space(.),'Nový pramen')]"));
    await opened(300);
    await click(By.xpath(`${TOP}//button[contains(normalize-space(.),'Vyplnit z webu archivu')]`));
    await put(await inTop(By.css(".paste textarea")), ACTA);
    await wait(1500);
    await shot("vyplnit-z-archivu", TOP);
  },
  async "prevod-matrik"() {
    await load("Matriky");
    await menu("Rodokmen", "Prameny…");
    await opened();
    await mb("Převést poznámky Matriky…");
    await opened(900);
    await poke(By.xpath("(//*[@aria-modal]//button[normalize-space(.)='▸'])[1]"));
    await wait(500);
    await shot("prevod-matrik", TOP, [
      { q: "(//*[@aria-modal]//select[option[normalize-space(.)='Nový pramen']]/..)[1]", n: 1, right: true, pad: 2 },
      { q: "(//*[@aria-modal]//select[option[normalize-space(.)='Sloučit do…']])[1]", n: 2, right: true, pad: 2 },
      { q: "(//*[@aria-modal]//table)[1]", n: 3, right: true, pad: 2 },
      { q: "//*[@aria-modal]//label[contains(.,'Převedené řádky')]", n: 4, right: true, pad: 3 },
    ]);
  },
};

/** Text stránky matriky zkopírovaný z webu Acta Publica. */
const ACTA = `ACTA PUBLICA
Vyhledávání
Aktuality
Dokumenty
Nápověda
Matrika
Číslo knihy
7858
Původce
Kostelec u Holešova
Narození: 1837 - 1881
Oddaní: -
Zemřelí: -
Index narození: -
Index oddaní: -
Index zemřelí: -
Obce a jiné lokality
Kostelec u Holešova, okres: Kroměříž
Technické informace
`;
