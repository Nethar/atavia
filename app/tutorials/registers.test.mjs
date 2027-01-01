// Ukázky k návodu „Jak doložit předky matrikami“ (napoveda/navod-matriky.html).
// Rodina je smyšlená, stránka matriky (register-page.jpg) je nakreslená.
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ancestorsTree, By, byText, click, containing, driver, el, Key, modal, settled, useApp } from "../e2e/helpers.mjs";
import { button, fact, inTop, openEvent } from "../e2e/records.mjs";
import { film, scene, tidy, wait } from "./camera.mjs";
import "./family.mjs"; // jména téže rodiny
import { data, inLanguage } from "./lang.mjs";

const BOOK = "Matrika N Telč 1880–1890, sign. 14205, Moravský zemský archiv v Brně";
const PAGE = path.resolve(import.meta.dirname, "register-page.jpg");

const person = (id, given, surname, sex, birth, death, links, more = "") =>
  `0 @I${id}@ INDI\n1 NAME ${given} /${surname}/\n1 SEX ${sex}\n${birth}${death}${more}${links.map((l) => `1 ${l}\n`).join("")}`;
const event = (tag, date, place, source = "") => `1 ${tag}\n2 DATE ${date}\n${place ? `2 PLAC ${place}\n` : ""}${source ? `2 SOUR @${source}@\n3 PAGE pag. 41\n` : ""}`;
const family = (id, husband, wife, wedding, ...children) =>
  `0 @F${id}@ FAM\n1 HUSB @I${husband}@\n1 WIFE @I${wife}@\n${wedding}${children.map((c) => `1 CHIL @I${c}@\n`).join("")}`;
const GEDCOM = `0 HEAD
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
${person(1, "Jaroslav", "Dvořák", "M", event("BIRT", "7 MAY 1910", "Telč", "S1"), event("DEAT", "1985", "Jihlava", "S3"), ["FAMC @F1@"])}\
${person(2, "Jindřich", "Dvořák", "M", event("BIRT", "1885", "Telč"), event("DEAT", "4 NOV 1950", "Telč", "S3"), ["FAMC @F2@", "FAMS @F1@"])}\
${person(3, "Marie", "Šimková", "F", event("BIRT", "2 FEB 1889", "Třebíč", "S1"), event("DEAT", "1962", "Telč"), ["FAMC @F3@", "FAMS @F1@"])}\
${person(4, "Josef", "Dvořák", "M", "", "1 DEAT Y\n", ["FAMS @F2@"], `1 OCCU ${data("rolník")}\n2 PLAC Telč\n`)}\
${person(5, "Anna", "Benešová", "F", "", "1 DEAT Y\n", ["FAMS @F2@"])}\
${person(6, "Jan", "Šimek", "M", event("BIRT", "1860", "Třebíč"), "1 DEAT Y\n", ["FAMS @F3@"])}\
${person(7, "Božena", "Kubátová", "F", "", "1 DEAT Y\n", ["FAMS @F3@"])}\
${family(1, 2, 3, event("MARR", "14 JUN 1908", "Telč", "S2"), 1)}\
${family(2, 4, 5, "", 2)}\
${family(3, 6, 7, "", 3)}\
0 @S1@ SOUR
1 TITL ${data("Matrika N Telč 1900–1912")}
0 @S2@ SOUR
1 TITL ${data("Matrika O Telč 1899–1915")}
0 @S3@ SOUR
1 TITL ${data("Matrika Z Telč 1940–1950")}
0 TRLR
`;

const card = "//div[contains(@class,'card-editor')]";
const eventRow = (kind) => `${card}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='${kind}']]`;
const treeRow = (name, letter) =>
  By.xpath(`//*[local-name()='g'][contains(@class,'node')][.//*[local-name()='text'][contains(.,'${name}')]]//*[local-name()='g'][@data-fact][starts-with(@data-fact,'${letter}')]/*[local-name()='rect']`);
const listed = (given) => By.xpath(`//ul[contains(@class,'people')]//button[contains(@data-name,'${given}')]`);

useApp({ inlineCard: true });
inLanguage();

scene("příprava rodokmenu", async () => {
  await driver.manage().window().setRect({ width: 1440, height: 900 });
  const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-navody-"));
  const [ged, saved] = [path.join(dir, "Dvořákovi.ged"), path.join(dir, "Dvořákovi.atavia")];
  writeFileSync(ged, GEDCOM);
  const failed = await driver.executeAsyncScript(
    "const done = arguments[2]; window.__TAURI_INTERNALS__.invoke('gedcom_import', { path: arguments[0], options: {}, saveTo: arguments[1] }).then(() => done(null), (e) => done(String(e?.message ?? e)))",
    ged,
    saved,
  );
  if (failed) throw new Error(failed);
  await driver.executeScript(
    "for (const k of ['treeLook', 'treeSettingsOpen']) localStorage.removeItem(k); localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Dvořákovi' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(listed("Jaroslav"));
  await el(containing("Jaroslav", "h1"));
  await tidy();
});

scene("navod-prehled", async (name) => {
  const cam = await film(name);
  await cam.say("Vyberte osobu, od které chcete jít do minulosti, a otevřete Strom.");
  await cam.click(By.css("[data-view=tree]"));
  await cam.click(By.css('button[data-mode="ancestors"]'));
  await cam.click(By.xpath("//button[@role='menuitem'][contains(., 'Všichni předci')]"));
  await cam.say("Nad stromem zapněte Co je doložené.");
  await cam.click(By.css("[data-option=evidence]"), { after: 1200 });
  await cam.look(...(await driver.findElements(By.css("svg g.node"))));
  await cam.say("Zelené už máte z matriky, u žlutého zápis chybí, šedé nevíte.");
  cam.poster();
  cam.hold(2500);
  await cam.end();
});

scene("navod-narozeni", async (name) => {
  await click(By.css("[data-view=card]"));
  await click(listed("Jindřich"));
  await el(containing("Jindřich", "h1"));
  await settled();
  const cam = await film(name);
  await cam.say("V rodině se vědělo jen „narozen 1885 v Telči“. Matrika řekne přesný den.");
  await cam.click(By.xpath(`${card}//button[contains(@class,'summary')][.//span[normalize-space(.)='Narození']]`));
  await cam.look(By.xpath(eventRow("Narození")));
  await cam.say("Rok přepište na celé datum.");
  await cam.click(By.xpath(`(${eventRow("Narození")}//input)[1]`));
  await driver.executeScript("document.activeElement.select()");
  await cam.type("12.3.1885");
  await cam.say("Den křtu patří do vlastního řádku.");
  await cam.click(By.xpath(`(${eventRow("Křest")}//input)[1]`));
  await cam.type("15.3.1885");
  await cam.key(Key.TAB);
  cam.poster();
  await cam.end();
});

const birth = eventRow("Narození");
const top = (xpath) => By.xpath(`(//*[@aria-modal])[last()]${xpath}`);

scene("navod-kniha", async (name) => {
  const cam = await film(name);
  await cam.say("U narození klikněte na + Pramen.");
  await cam.click(By.xpath(`(${birth}//button[normalize-space(.)='+ Pramen'])[1]`));
  await inTop(By.css("[data-source-picker]"));
  await cam.refresh();
  await cam.look(top("//section[contains(@class,'book')]"), top("//div[contains(@class,'two')]"));
  await cam.say("Do Pramene vložte celý popis knihy na jednom řádku.");
  await cam.paste(BOOK);
  await cam.hold(1200);
  await cam.say("Atavia ho rozdělí do políček. Zkontrolujte je.");
  cam.poster();
  await cam.hold(1800);
  await cam.look(top("//section[contains(@class,'book')]"), top("//input[contains(@class,'page')]"));
  await cam.say("Pod knihu napište stranu, na které zápis je.");
  await cam.click(top("//input[contains(@class,'page')]"));
  await cam.type("pag. 75");
  await cam.end();
});

scene("navod-vyrez", async (name) => {
  const cam = await film(name);
  await cam.look(top(""));
  await cam.say("Vložte stránku matriky: soubor, nebo výřez obrazovky.");
  await driver.executeScript("window.__mediaPick = [arguments[0]]", PAGE);
  await cam.click(top("//button[normalize-space(.)='vybrat soubor…']"));
  await el(By.css(".photo > img"));
  await wait(1000);
  await cam.refresh();
  await cam.say("Klikněte na Označit zápis a táhněte myší přes svůj řádek.");
  await cam.click(top("//button[normalize-space(.)='▭ Označit zápis']"));
  await cam.look(By.css(".photo > img"));
  await cam.drag(By.css(".photo > img"), [0.035, 0.474], [0.965, 0.594]);
  cam.poster();
  await cam.hold(1500);
  await cam.look(top(""));
  await cam.say("Zaškrtněte všechno, co v zápisu stojí. Třeba i křest a povolání otce.");
  await cam.click(await fact("Křest"));
  await cam.click(await fact("rolník"));
  await cam.say("Uložte.");
  await cam.click(top("//button[normalize-space(.)='Uložit']"), { after: 200 });
  await cam.look(By.xpath(birth));
  await cam.say("U narození i křtu je teď zápis s výřezem, knihou a stranou.");
  await cam.hold(1500);
  await cam.end();
});

scene("navod-rodice", async (name) => {
  await click(listed("Josef"));
  await el(containing("Josef", "h1"));
  await settled();
  const cam = await film(name);
  await cam.look(By.css("section.person"));
  await cam.say("Zápis jmenuje i Jindřichova dědečka: Josef je „syn Františka Dvořáka“.");
  await cam.click(byText("+ Přidat otce", "button"));
  await modal();
  await cam.refresh(200);
  await cam.look(top(""));
  await cam.say("Zapište, co víte. Zbytek doplníte, až najdete další matriku.");
  await cam.click(top("//input[@placeholder='Jméno']"));
  await driver.executeScript("document.activeElement.select()");
  await cam.type("František");
  cam.poster();
  await cam.click(top("//button[normalize-space(.)='Přidat']"), { after: 200 });
  await cam.look();
  await cam.say("Rodokmen má o generaci víc.");
  await cam.hold(800);
  await cam.end();
});

scene("navod-dal", async (name) => {
  await click(listed("Jaroslav"));
  await el(containing("Jaroslav", "h1"));
  await settled();
  const cam = await film(name);
  await cam.say("Vraťte se do Stromu.");
  await cam.click(By.css("[data-view=tree]"), { after: 1000 });
  await cam.look(...(await driver.findElements(By.css("svg g.node"))));
  await cam.say("Jindřichovo narození zezelenalo a nahoře přibyl František.");
  cam.poster();
  await cam.hold(1500);
  await cam.say("Na řadě je svatba Josefa a Anny. Kliknutím na O ji otevřete.");
  await cam.click(By.xpath("(//*[local-name()='g'][@data-fact][starts-with(@data-fact,'O')][.//*[contains(.,'nevíme')]]/*[local-name()='rect'])[1]"), { after: 100 });
  await cam.look(top(""));
  await cam.say("Až ji v matrice najdete, zapište ji sem stejným způsobem.");
  await cam.hold(1500);
  await cam.end();
  await (await inTop(button("Zavřít"))).click();
});

scene("navod-hledani", async (name) => {
  await click(By.css("[data-view=card]"));
  await click(listed("Jan"));
  await el(containing("Jan", "h1"));
  await settled();
  const cam = await film(name);
  await cam.say("Nevíte, ve kterém archivu hledat? Klikněte na Hledat online.");
  await cam.click(byText("Hledat online", "button"), { after: 200 });
  await cam.look(top(""));
  await cam.say("Uvidíte archiv i roky a tlačítko, které otevře jeho matriky.");
  cam.poster();
  await cam.hold(2000);
  await cam.click(top("//button[normalize-space(.)='Zavřít']"));
  await cam.look();
  await cam.say("Když v knize nic není, zapište si to: + Kde už jsem hledal.");
  await cam.click(By.css("[data-open-search]"));
  await cam.click(By.css("[data-search-log] [data-source-picker]"));
  await cam.paste("Matrika N Třebíč 1855–1864, sign. 13788, Moravský zemský archiv v Brně");
  await cam.look(top(""));
  await cam.click(top("//button[normalize-space(.)='Přidat']"), { after: 200 });
  await cam.look(By.css("[data-search-log]"));
  await cam.say("Připište roky, které jste prošli. Za rok to budete vědět.");
  await cam.type("1858–1862");
  await cam.key(Key.TAB);
  await cam.hold(800);
  await cam.end();
});
