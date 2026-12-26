// Spojení s jiným rodokmenem: ruční označení shodné osoby, spojení a Zpět.
// Druhý rodokmen je malý syntetický soubor ve formátu Ancestry 1 (.rodx).
import assert from "node:assert/strict";
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { By, byText, click, containing, driver, el, gone, inModal as findInModal, modal, useApp, menu, newTree } from "./helpers.mjs";

useApp();

/** Prvek v okně; obsah okna se po každém kroku teprve načítá, proto se na něj počká. */
async function inModal(locator) {
  let found = null;
  await driver.wait(async () => (found = await findInModal(locator).catch(() => null)), 10000, `v okně chybí ${locator}`);
  return found;
}

const inside = (locator) => By.xpath("." + locator.value);
// Tlačítko okna, až se objeví a jde stisknout: okno se otevře dřív, než se druhý soubor načte.
const press = (label) => click(By.xpath(`//*[@aria-modal]//button[normalize-space(.)="${label}"][not(@disabled)]`));
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-merge-"));
const other = path.join(dir, "druhy.rodx");

/** Volání příkazu programu, vrátí jeho výsledek. */
const call = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(done, (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

const person = (n, given, surname, sex, birth, parents = "") =>
  `<Person><Number>${n}</Number><ID>${n}</ID><FirstName>${given}</FirstName><LastName>${surname}</LastName>` +
  `<Gender>${sex}</Gender><Locked>false</Locked><IsLiving>false</IsLiving>` +
  `<Birth><Date>${birth}</Date><Place>Brno</Place></Birth><Head>false</Head>${parents}<InsertDate/><LastChange/></Person>`;

writeFileSync(
  other,
  `<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><Version><MajorVersion>1</MajorVersion><MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>
<General><Name>Druhý</Name><ActivePerson>1</ActivePerson></General><Photos/><Documents/><Files/><Groups/>
<People>
${person(1, "Jan", "Spojený", "M", "12.3.1890")}
${person(2, "Marie", "Spojená", "F", "1895")}
${person(3, "Anna", "Spojená", "F", "1920", "<Father>1</Father><Mother>2</Mother>")}
</People>
<Partnerships><Partnership><Partner1>1</Partner1><Partner2>2</Partner2><Tag1>0</Tag1><Tag2>0</Tag2><Type>1</Type><WeddingDate>1.6.1919</WeddingDate><WeddingPlace>Brno</WeddingPlace></Partnership></Partnerships>
<Trees/></Ancestry>`,
);

test("spojení s jiným rodokmenem", async () => {
  await newTree();
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Jan");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Spojený");
  await (await inModal(inside(byText("Přidat", "button")))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("1 z 1 osob"));

  await driver.executeScript("window.__mergePick = arguments[0]", other);
  await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
  await el(containing("Samostatné (3)"));

  // Jan v tomto rodokmenu nemá datum narození, shodu označíme ručně
  const row = await el(By.xpath("//tr[.//td[contains(., 'Jan Spojený')]]"));
  await (await row.findElement(inside(byText("Shodná s…", "button")))).click();
  await (await inModal(inside(containing("Jan", "button")))).click();
  await (await inModal(inside(byText("Označit jako shodnou", "button")))).click();
  await el(containing("Spojované (1)"));
  await el(containing("označeno ručně"));

  await press("Pokračovat");
  await el(containing("žádné údaje neliší"));
  // název souboru je i v titulku okna; těsně před spojením vznikne záloha
  const tree = await driver.executeScript("return JSON.parse(localStorage.getItem('recentFiles'))[0].path");
  assert.equal(await call("plugin:window|title", { label: "main" }), `${path.basename(tree)} — Atavia 2`);
  // zálohy se jmenují podle vteřiny: ta z otevření už musí být starší
  const before = (await call("list_backups", { path: tree }))[0]?.path;
  await driver.sleep(1100);
  await press("Spojit rodokmeny");
  await gone(By.css("[aria-modal]"));
  await el(containing("3 z 3 osob"));
  await el(containing("Anna Spojená"));
  assert.notEqual((await call("list_backups", { path: tree }))[0].path, before);

  // celé spojení vrátí jeden krok Zpět
  await click(By.css('button[title^="Zpět: spojení s rodokmenem druhy"]'));
  await el(containing("1 z 1 osob"));
});

// GEDCOM jen se změnami: osoba se pozná podle čísla, doplní se a podruhé už se nic nezmění.
test("načtení změn ze souboru GEDCOM", async () => {
  const ged = path.join(dir, "zmeny.ged");
  writeFileSync(
    ged,
    `0 HEAD
1 SOUR SKRIPT
1 GEDC
2 VERS 5.5.1
1 CHAR UTF-8
0 @a@ INDI
1 REFN 1
1 NAME Jan /Spojený/
1 SEX M
1 DEAT
2 DATE 5 MAY 1960
0 @b@ INDI
1 REFN m1
1 NAME Božena /Spojená/
1 SEX F
1 _VLASTNI x
0 @f@ FAM
1 HUSB @a@
1 WIFE @b@
0 TRLR
`,
  );
  const load = async () => {
    await driver.executeScript("window.__mergePick = arguments[0]", ged);
    await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
  };
  await load();
  await el(containing("Spojované (1)"));
  await el(containing("stejné ID"));
  await el(containing("1 upozornění k souboru"));
  await press("Pokračovat");
  await press("Spojit rodokmeny");
  await gone(By.css("[aria-modal]"));
  await el(containing("2 z 2 osob"));

  await load();
  await el(containing("Spojované (2)"));
  await press("Pokračovat");
  await el(containing("žádné údaje neliší"));
  await press("Spojit rodokmeny");
  await gone(By.css("[aria-modal]"));
  await el(containing("V souboru není nic nového"));
  await el(containing("2 z 2 osob"));
});

// Jiná poznámka v GEDCOM: okno ukáže obě znění a nabídne nahradit, nechat starou, nechat obě.
test("jiná poznámka ze souboru GEDCOM", async () => {
  const ged = path.join(dir, "poznamka.ged");
  const load = async (note) => {
    writeFileSync(
      ged,
      `0 HEAD\n1 SOUR SKRIPT\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @a@ INDI\n1 REFN 1\n1 NAME Jan /Spojený/\n1 NOTE ${note}\n0 TRLR\n`,
    );
    await driver.executeScript("window.__mergePick = arguments[0]", ged);
    await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
    await el(containing("Spojované (1)"));
    await press("Pokračovat");
  };
  const merge = async () => {
    await press("Spojit rodokmeny");
    await gone(By.css("[aria-modal]"));
  };
  await load("Původní znění");
  await el(containing("žádné údaje neliší"));
  await merge();

  await load("Opravené znění");
  await inModal(inside(containing("Původní znění", "div")));
  await inModal(inside(containing("Opravené znění", "div")));
  await inModal(By.xpath(".//label[contains(concat(' ', @class, ' '), ' on ') and contains(., 'Nechat obě')]"));
  await inModal(inside(containing("Nechat starou", "label")));
  await (await inModal(inside(containing("Nahradit starou novou", "label")))).click();
  await merge();

  await load("Opravené znění");
  await el(containing("žádné údaje neliší"));
  await merge();
  await el(containing("V souboru není nic nového"));
});

// Víc odlišných poznámek: volbu z jedné jde použít u všech podobných, ostatní údaje zůstanou.
test("použít volbu u všech podobných", async () => {
  const ged = path.join(dir, "opravy.ged");
  const people = ["Adam", "Beata", "Cyril"];
  const life = ["Narodil se v chalupě č. 9.", "Vyučil se tkadlcem.", "Oženil se ve 24 letech.", "Měl sedm dětí.", "Zemřel na souchotiny."]
    .map((line) => `\n2 CONT ${line}`)
    .join("");
  const load = async (note, born) => {
    const records = people.map(
      (n, i) => `0 @p${i}@ INDI\n1 REFN n${i}\n1 NAME ${n} /Hromadný/\n1 SEX ${n === "Beata" ? "F" : "M"}\n1 BIRT\n2 DATE ${born + i}\n1 NOTE ${note} ${n}${life}`,
    );
    writeFileSync(ged, `0 HEAD\n1 SOUR SKRIPT\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n${records.join("\n")}\n0 TRLR\n`);
    await driver.executeScript("window.__mergePick = arguments[0]", ged);
    await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
    await press("Pokračovat");
  };
  const merge = async () => {
    await press("Spojit rodokmeny");
    await gone(By.css("[aria-modal]"));
  };
  await load("Starý životopis:", 1850);
  await merge();

  await load("Nový životopis:", 1860);
  // volba se nabídne podobným až u políčka, kde uživatel vybral
  assert.equal((await driver.findElements(By.xpath("//*[@aria-modal]//button[contains(., 'podobných')]"))).length, 0);
  await (await inModal(By.xpath("(.//*[contains(@class, 'answers')]//label[contains(., 'Nahradit starou novou')])[2]"))).click();
  const chosen = (text) => driver.findElements(By.xpath(`//*[@aria-modal]//label[contains(concat(' ', @class, ' '), ' on ') and contains(., '${text}')]`));
  assert.equal((await chosen("Nahradit starou novou")).length, 1);
  if (process.env.SHOT_NOTES) {
    await driver.sleep(9000);
    writeFileSync(process.env.SHOT_NOTES, await driver.takeScreenshot(), "base64");
  }
  await (await inModal(inside(byText("Použít u všech podobných (3)", "button")))).click();
  await inModal(inside(containing("Použito u všech podobných (3)", "span")));
  assert.equal((await chosen("Nahradit starou novou")).length, 3);
  // data narození jsou jiný údaj, zůstala na hodnotě tohoto rodokmenu
  assert.equal((await chosen("tento")).length, 3);
  await merge();

  // poznámky už souhlasí, data narození zůstala původní a liší se dál
  await load("Nový životopis:", 1860);
  await inModal(inside(containing("1861", "label")));
  assert.equal((await driver.findElements(By.css("[aria-modal] .conflict.note"))).length, 0);
  await (await inModal(inside(byText("Zrušit", "button")))).click();
  await gone(By.css("[aria-modal]"));
});

/** Smyšlená stránka matriky: řádky v různých barvách, aby se výřezy lišily. */
async function page() {
  const data = await driver.executeScript(`
    const c = Object.assign(document.createElement("canvas"), { width: 300, height: 200 });
    const x = c.getContext("2d");
    x.fillStyle = "#f1e6c8"; x.fillRect(0, 0, 300, 200);
    x.font = "16px serif";
    for (let i = 0; i < 9; i++) { x.fillStyle = i < 4 ? "#3b2a1a" : "#1a3b6a"; x.fillText("Zápis číslo " + (i + 1) + " ze smyšlené matriky", 24, 20 + i * 21); }
    return c.toDataURL("image/png").split(",")[1];`);
  return Buffer.from(data, "base64");
}

// Rámeček na snímku a záznam _REMOVE: okno ukáže oba výřezy a zeptá se, co odpojit.
test("jiný rámeček a odpojení ze souboru GEDCOM", async () => {
  await driver.executeScript("window.__mergePick = undefined");
  const image = path.join(dir, "strana.png");
  writeFileSync(image, await page());
  const ged = path.join(dir, "ramecek.ged");
  const load = async (records) => {
    writeFileSync(ged, `0 HEAD\n1 SOUR SKRIPT\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n${records}\n0 TRLR\n`);
    await driver.executeScript("window.__mergePick = arguments[0]", ged);
    await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
    await press("Pokračovat");
  };
  const merge = async () => {
    await press("Spojit rodokmeny");
    await gone(By.css("[aria-modal]"));
  };
  const record = (top) =>
    `0 @a@ INDI\n1 REFN 1\n1 NAME Jan /Spojený/\n1 BIRT\n2 DATE 1890\n2 SOUR @s@\n3 PAGE 5\n3 OBJE\n4 FILE strana.png\n` +
    `4 _CROP\n5 LEFT 20\n5 TOP ${top}\n5 WIDTH 260\n5 HEIGHT 60\n0 @s@ SOUR\n1 TITL Matrika Brno`;
  await load(record(20));
  await el(containing("žádné údaje neliší"));
  // obrázek je jen na disku: pod seznamem osob jde zvolit, že tam zůstane; výchozí je vložit ho
  await (await inModal(inside(byText("← Shodné osoby", "button")))).click();
  const embed = await inModal(By.xpath(".//label[contains(., 'vše vložit do rodokmenu')]/input"));
  assert.equal(await embed.isSelected(), true);
  if (process.env.SHOT_MEDIA) writeFileSync(process.env.SHOT_MEDIA, await driver.takeScreenshot(), "base64");
  await press("Pokračovat");
  await merge();

  await load(record(120));
  await inModal(inside(containing("Rámeček na snímku", "span")));
  const thumbs = await driver.findElements(By.css("[aria-modal] .option .thumb img"));
  assert.equal(thumbs.length, 2);
  await driver.wait(async () => (await thumbs[1].getCssValue("visibility")) === "visible", 5000);
  await (await inModal(By.xpath("(.//label[contains(@class, 'option')])[2]"))).click();
  if (process.env.SHOT) writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");
  await merge();
  await load(record(120));
  await el(containing("žádné údaje neliší"));
  await merge();

  // soubor jen s odpojením: nikdo nepřibude, partnerka odejde ze svazku
  await load("0 _REMOVE\n1 _PERSON m1\n2 NAME Božena /Spojená/\n1 _FROM 1\n2 NAME Jan /Spojený/");
  await inModal(inside(containing("odpojit", "label")));
  await (await inModal(inside(byText("vše z rodokmenu ramecek", "button")))).click();
  await merge();
  await load("0 _REMOVE\n1 _PERSON m1\n2 NAME Božena /Spojená/\n1 _FROM 1\n2 NAME Jan /Spojený/");
  await el(containing("žádné údaje neliší"));
  await merge();
  await el(containing("5 z 5 osob"));
});

// Přesnější datum je předem vybrané, u nesouhlasného zůstane staré a program to po načtení řekne.
test("přesnější datum ze souboru GEDCOM", async () => {
  const ged = path.join(dir, "presnejsi.ged");
  const load = async (birth) => {
    writeFileSync(
      ged,
      `0 HEAD\n1 SOUR SKRIPT\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @a@ INDI\n1 REFN p1\n1 NAME Dalimil /Přesný/\n1 SEX M\n1 BIRT\n2 DATE ${birth}\n0 TRLR\n`,
    );
    await driver.executeScript("window.__mergePick = arguments[0]", ged);
    await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
    await press("Pokračovat");
  };
  const merge = async () => {
    await press("Spojit rodokmeny");
    await gone(By.css("[aria-modal]"));
  };
  const chosen = (text) => inModal(By.xpath(`.//label[contains(concat(' ', @class, ' '), ' on ') and contains(., '${text}')]`));
  await load("ABT 1754");
  await merge();

  await load("ABT 3 NOV 1754");
  await chosen("okolo 3.11.1754");
  await el(containing("Přesnější datum nebo místo je už vybrané"));
  await merge();

  await load("1760");
  await chosen("okolo 3.11.1754");
  await merge();
  await el(containing("U 1 údaje zůstala dosavadní hodnota"));
});

// Omylem spojenou osobu jde najít podle jména z obou rodokmenů a odpojit přímo u rozdílů.
test("hledání podle obou jmen a odpojení u rozdílů", async () => {
  const ged = path.join(dir, "jmenovec.ged");
  writeFileSync(ged, "0 HEAD\n1 SOUR SKRIPT\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @a@ INDI\n1 REFN p1\n1 NAME Dalimil /Druhý/\n1 SEX M\n1 BIRT\n2 DATE 1801\n0 @b@ INDI\n1 REFN x9\n1 NAME Jan /Spojený/\n1 SEX M\n1 BIRT\n2 DATE 12 MAR 1890\n0 TRLR\n");
  await driver.executeScript("window.__mergePick = arguments[0]", ged);
  await menu("Soubor", "Importovat", "Přidat z GEDCOM nebo jiného rodokmenu…");
  const search = await inModal(By.css('input[type="search"]'));
  // Jan se poznal jen podle jména a narození, Dalimil podle ID
  const rows = () => driver.findElements(By.css("[aria-modal] tbody tr"));
  await (await inModal(inside(byText("Ke kontrole (1)", "button")))).click();
  assert.equal((await rows()).length, 1);
  await inModal(inside(containing("Jan Spojený", "td")));
  if (process.env.SHOT_CHECK) writeFileSync(process.env.SHOT_CHECK, await driver.takeScreenshot(), "base64");
  await (await inModal(inside(byText("Všechny (2)", "button")))).click();
  for (const text of ["druhy", "presny"]) {
    await search.clear();
    await search.sendKeys(text);
    await inModal(inside(containing("Dalimil Druhý", "td")));
  }
  await search.clear();
  await search.sendKeys("nikdotakovy");
  await inModal(inside(containing("Nikdo nevyhovuje", "td")));
  await (await inModal(inside(byText("Pokračovat", "button")))).click();
  await inModal(inside(containing("jmenovec: Dalimil Druhý", "h3")));
  if (process.env.SHOT_APART) writeFileSync(process.env.SHOT_APART, await driver.takeScreenshot(), "base64");
  await (await inModal(By.xpath(".//h3[contains(., 'Dalimil')]//button"))).click();
  await gone(containing("Dalimil Druhý", "h3"));
  await inModal(inside(containing("Jan Spojený", "h3")));
  await (await inModal(inside(byText("Zrušit", "button")))).click();
  await gone(By.css("[aria-modal]"));
});
