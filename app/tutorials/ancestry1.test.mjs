// Ukázky k návodu „Přechod z Ancestry 1“ (napoveda/navod-ancestry1.html).
// Rodokmen ve formátu Ancestry 1 vzniká ze smyšlené rodiny ve family.mjs.
import { spawn } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { By, byText, click, containing, driver, el, exe, gone, Key, modal, settled, useApp } from "../e2e/helpers.mjs";
import { film, scene, tidy } from "./camera.mjs";
import { FAMILIES, freshStart, listed, PEOPLE } from "./family.mjs";
import { data, inLanguage } from "./lang.mjs";

const MONTHS = "JAN FEB MAR APR MAY JUN JUL AUG SEP OCT NOV DEC".split(" ");
const place = (value) => {
  const [date, where] = value.replace("+", "").split("|");
  return `<Date>${date.replace(/^(\d+) (\w+) /, (_, d, m) => `${d}.${MONTHS.indexOf(m) + 1}.`)}</Date><Place>${where}</Place>`;
};
/** Poznámky „Informace o matrikách“, jak je lidé v Ancestry 1 psali. */
const NOTES = {
  1: "Narození: Matrika N Telč 1900–1912, fol. 88",
  2: "Narození: Matrika N Telč 1880–1890, fol. 41\nZemřel: Matrika Z Telč 1940–1950, fol. 12",
  4: "Narození: Matrika N Telč 1843–1860, fol. 105",
  40: "Narození: Matrika N Telč 1912–1920, fol. 17",
  42: "Narození: Matrika N Telč 1880–1890, fol. 97",
};
/** Uložený strom: [osoba, x, y]. */
const VIEW = [[2, 360, 300], [4, 160, 150], [5, 560, 150], [8, 40, 0], [9, 260, 0], [10, 460, 0], [11, 680, 0]];
const RODX = `<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><Version><MajorVersion>1</MajorVersion><MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>
<General><Name>Dvořákovi</Name><ActivePerson>2</ActivePerson></General><Photos/><Documents/><Files/><Groups/>
<People>${PEOPLE.map(([id, given, surname, sex, birth, death, work, parents]) => {
  const family = FAMILIES.find((f) => f[0] === parents);
  return `<Person><Number>${id}</Number><ID>${id}</ID><FirstName>${given}</FirstName><LastName>${surname}</LastName><Gender>${sex}</Gender><Locked>false</Locked><IsLiving>false</IsLiving>
<Birth>${place(birth)}</Birth><Death>${place(death)}</Death><Head>false</Head>${family ? `<Father>${family[1]}</Father><Mother>${family[2]}</Mother>` : ""}
${work ? `<Occupation><Text>${data(work)}</Text><From/><To/></Occupation>` : ""}${NOTES[id] ? `<RegistryText>${NOTES[id].split("\n").map((l) => `<TextLine>${l}</TextLine>`).join("")}</RegistryText>` : ""}<InsertDate/><LastChange/></Person>`;
}).join("\n")}</People>
<Partnerships>${FAMILIES.map(([, a, b, wedding]) => {
  const [, date, where] = /<Date>(.*)<\/Date><Place>(.*)<\/Place>/.exec(place(wedding));
  return `<Partnership><Partner1>${a}</Partner1><Partner2>${b}</Partner2><Tag1>0</Tag1><Tag2>0</Tag2><Type>1</Type><WeddingDate>${date}</WeddingDate><WeddingPlace>${where}</WeddingPlace></Partnership>`;
}).join("")}</Partnerships>
<Trees><Tree><Name>Vývod Jindřicha</Name><FreeID>20</FreeID><Entities>${VIEW.map(([id, x, y]) => `<EntityPerson X="${x}" Y="${y}"><ID>${id}</ID><Person>${id}</Person><Background>16777215</Background><Border>0</Border><Head>false</Head><Font/></EntityPerson>`).join("")}
${[[4, 2], [5, 2], [8, 4], [9, 4], [10, 5], [11, 5]].map(([a, b], i) => `<EntityLine><ID>${30 + i}</ID><Color>0</Color><Entity1>${a}</Entity1><Entity2>${b}</Entity2></EntityLine>`).join("")}</Entities></Tree></Trees></Ancestry>`;

const top = (xpath) => By.xpath(`(//*[@aria-modal])[last()]${xpath}`);
const button = (text) => top(`//button[normalize-space(.)='${text}']`);

useApp({ inlineCard: true });
inLanguage();

scene("příprava okna", async () => {
  await driver.manage().window().setRect({ width: 1440, height: 900 });
  await freshStart();
  await tidy();
});

scene("navod-prechod-otevreni", async (name) => {
  const file = path.join(mkdtempSync(path.join(os.tmpdir(), "atavia-prechod-")), "Dvořákovi.rodx");
  writeFileSync(file, RODX);
  const cam = await film(name);
  await cam.say("Klikněte na Otevřít rodokmen… a vyberte svůj starý soubor.");
  await cam.look(byText("Atavia 2", "h1"), byText("Nový rodokmen", "button"));
  await cam.point(byText("Otevřít rodokmen…", "button"));
  // výběr souboru je okno systému a natočit nejde; soubor předá druhé spuštění programu
  spawn(exe, [file], { stdio: "ignore" });
  await el(containing("Jindřich Dvořák", "h1"), 20000);
  await cam.refresh(300);
  await cam.look();
  await cam.say("Atavia se zeptá, kam uložit nový soubor. Starý zůstane beze změny.");
  await cam.hold(1200);
  await cam.say("Vlevo je seznam osob, vpravo karta. Údaje se píšou rovnou do ní.");
  await cam.click(listed("Karel", "Dvořák"));
  cam.poster();
  await cam.hold(1500);
  await cam.say("Tlačítko Uložit chybí schválně. Každá změna se uloží hned.");
  await cam.look(By.css("header .saved"), By.css("header .tree-name"));
  await cam.hold(1200);
  await cam.end();
});

scene("navod-prechod-matriky", async (name) => {
  const cam = await film(name);
  await cam.say("Poznámky o matrikách z Ancestry 1 změníte na skutečné prameny.");
  await cam.click(By.xpath("//*[@role='menubar']//button[contains(@class,'top')][normalize-space(text()[1])='Rodokmen']"));
  await cam.click(By.xpath("//*[@role='menu']/button[@role='menuitem'][contains(.,'Prameny…')]"), { after: 200 });
  await modal();
  await cam.refresh(300);
  await cam.look(top(""));
  await cam.click(button("Převést poznámky Matriky…"), { after: 300 });
  await cam.look(top(""));
  await cam.say("Atavia poznala knihy, strany i události. Názvy můžete opravit.");
  cam.poster();
  await cam.hold(2500);
  await cam.say("Převeďte je. Kdyby se výsledek nelíbil, vrátíte ho jedním Zpět.");
  await cam.click(top("//button[normalize-space(.)='Převést 6 zápisů']"), { after: 300 });
  await cam.look(top(""));
  await cam.hold(1500);
  await cam.end();
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
});

scene("navod-prechod-strom", async (name) => {
  const nodes = () => driver.findElements(By.css("svg g.node"));
  await click(listed("Josef", "Dvořák"));
  await el(containing("Josef", "h1"));
  const cam = await film(name);
  await cam.say("Stromy se kreslí samy. Otevřete Strom.");
  await cam.click(By.css("[data-view=tree]"), { after: 1200 });
  await cam.say("Vývod je teď pod tlačítkem Předci.");
  await cam.click(By.css('button[data-mode="ancestors"]'));
  await cam.click(By.xpath("//button[@role='menuitem'][contains(., 'Všichni předci')]"), { after: 1200 });
  await cam.look(...(await nodes()));
  cam.poster();
  await cam.hold(1200);
  await cam.look();
  await cam.say("Rozrod najdete pod tlačítkem Potomci.");
  await cam.click(By.css('button[data-mode="descendants"]'), { after: 1500 });
  await cam.look(...(await nodes()));
  await cam.hold(1000);
  await cam.look();
  await cam.say("Stromy uložené v Ancestry 1 jsou v nabídce Moje stromy.");
  await cam.click(By.css("button.my-trees"), { after: 1000 });
  await cam.click(By.xpath("//button[@role='menuitem'][contains(., 'Vývod Jindřicha')]"), { after: 2000 });
  await cam.end();
  await settled();
});
