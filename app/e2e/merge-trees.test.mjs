// Spojení s jiným rodokmenem: ruční označení shodné osoby, spojení a Zpět.
// Druhý rodokmen je malý syntetický soubor ve formátu Ancestry 1 (.rodx).
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { By, byText, click, containing, driver, el, gone, inModal, modal, useApp, menu, newTree } from "./helpers.mjs";

useApp();

const inside = (locator) => By.xpath("." + locator.value);
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-merge-"));
const other = path.join(dir, "druhy.rodx");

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

  await menu("Soubor", "Importovat", "Spojit s jiným rodokmenem…");
  await driver.executeScript("window.__mergePick = arguments[0]", other);
  await (await inModal(inside(byText("Vybrat rodokmen…", "button")))).click();
  await el(containing("Samostatné (3)"));

  // Jan v tomto rodokmenu nemá datum narození, shodu označíme ručně
  const row = await el(By.xpath("//tr[.//td[contains(., 'Jan Spojený')]]"));
  await (await row.findElement(inside(byText("Shodná s…", "button")))).click();
  await (await inModal(inside(containing("Jan", "button")))).click();
  await (await inModal(inside(byText("Označit jako shodnou", "button")))).click();
  await el(containing("Spojované (1)"));
  await el(containing("označeno ručně"));

  await (await inModal(inside(byText("Pokračovat", "button")))).click();
  await el(containing("žádné údaje neliší"));
  await (await inModal(inside(byText("Spojit rodokmeny", "button")))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("3 z 3 osob"));
  await el(containing("Anna Spojená"));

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
    await menu("Soubor", "Importovat", "Spojit s jiným rodokmenem…");
    await driver.executeScript("window.__mergePick = arguments[0]", ged);
    await (await inModal(inside(byText("Vybrat rodokmen…", "button")))).click();
  };
  await load();
  await el(containing("Spojované (1)"));
  await el(containing("stejné ID"));
  await el(containing("1 upozornění k souboru"));
  await (await inModal(inside(byText("Pokračovat", "button")))).click();
  await (await inModal(inside(byText("Spojit rodokmeny", "button")))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("2 z 2 osob"));

  await load();
  await el(containing("Spojované (2)"));
  await (await inModal(inside(byText("Pokračovat", "button")))).click();
  await el(containing("žádné údaje neliší"));
  await (await inModal(inside(byText("Spojit rodokmeny", "button")))).click();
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
    await menu("Soubor", "Importovat", "Spojit s jiným rodokmenem…");
    await driver.executeScript("window.__mergePick = arguments[0]", ged);
    await (await inModal(inside(byText("Vybrat rodokmen…", "button")))).click();
    await el(containing("Spojované (1)"));
    await (await inModal(inside(byText("Pokračovat", "button")))).click();
  };
  const merge = async () => {
    await (await inModal(inside(byText("Spojit rodokmeny", "button")))).click();
    await gone(By.css("[aria-modal]"));
  };
  await load("Původní znění");
  await el(containing("žádné údaje neliší"));
  await merge();

  await load("Opravené znění");
  await inModal(inside(containing("Původní znění", "div")));
  await inModal(inside(containing("Opravené znění", "div")));
  await inModal(By.xpath(".//label[contains(@class, 'on') and contains(., 'Nechat obě')]"));
  await inModal(inside(containing("Nechat starou", "label")));
  await (await inModal(inside(containing("Nahradit starou novou", "label")))).click();
  await merge();

  await load("Opravené znění");
  await el(containing("žádné údaje neliší"));
  await merge();
  await el(containing("V souboru není nic nového"));
});
