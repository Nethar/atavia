// Průvodce „Vyplnit z webu archivu“: text zkopírovaný z webu archivu vyplní nový pramen, vyplněná
// políčka zůstanou a kniha, která už v rodokmenu je, se nabídne místo založení druhé.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const PAGE = `N • Rokytnice
ArchivZA v Opavě
Původce matriky:
Farní úřad Kokory
Inventární číslo9942
SignaturaPř VIII 18
Popis obsahuN • 1860-1904
Územní rozsah (pův. text)Rokytnice
Místo uloženíZemský archiv v Opavě, pobočka Olomouc`;
const CITATION =
  "Státní oblastní archiv v Hradci Králové; Sbírka matrik Východočeského kraje (NAD 190); sign. 3095 (poř.č. 1314); římskokatolická matrika NAROZENÝCH, Zhoř (5.1843-10.1883), Svinná (od 1866)";

const BRNO = `ACTA PUBLICA
Matrika
Číslo knihy
12756
Původce
Křižanovice
Narození: 1784 - 1833
Oddaní: -
Zemřelí: -
Index narození: -
Index oddaní: -
Index zemřelí: -
`;
const BRNO_DETAILS = `Obce a jiné lokality
Rašovice (Raschowitz), okres: Vyškov
Technické informace
`;

const dialogs = () => driver.findElements(By.css("[aria-modal]"));
async function inTop(locator) {
  return driver.wait(async () => {
    try {
      return await (await dialogs()).at(-1).findElement(locator);
    } catch {
      return false;
    }
  }, 10000);
}
const button = (text) => By.xpath(`.//button[contains(normalize-space(.), ${JSON.stringify(text)})]`);
const press = async (text) => (await inTop(button(text))).click();
/** Hodnota políčka formuláře pramene podle popisku. */
const field = async (label) =>
  (await inTop(By.xpath(`.//label[starts-with(normalize-space(.), ${JSON.stringify(label)})]//*[self::input or self::textarea]`))).getAttribute("value");
async function paste(text) {
  // vložení ze schránky: WebDriver ji neovládá, políčko dostane celý text najednou
  await driver.executeScript(
    "arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('input', { bubbles: true }));",
    await inTop(By.css(".paste textarea")),
    text,
  );
}
async function newSource() {
  await press("Nový pramen");
  await press("Vyplnit z webu archivu");
  await inTop(By.css(".paste textarea"));
}
const closed = (n) => driver.wait(async () => (await dialogs()).length === n, 5000, "průvodce se nezavřel");

test("text z archivu vyplní nový pramen a známou knihu nabídne", async () => {
  await newTreeWithPerson();
  await click(byText("Rodokmen", "button"));
  await click(containing("Prameny…", "button"));

  // nepoznaný text nejde potvrdit
  await newSource();
  await paste("něco úplně jiného");
  await inTop(containing("Tenhle text Atavia nepoznala"));
  assert.equal(await (await inTop(By.css("button.primary"))).isEnabled(), false);

  await paste(PAGE);
  await inTop(By.xpath(".//dd[contains(., 'Farní úřad Kokory')]"));
  await press("Vyplnit");
  await closed(1);
  assert.equal(await field("Název"), "Matrika N Rokytnice 1860–1904");
  assert.equal(await field("Původce"), "Farní úřad Kokory");
  assert.equal(await field("Archiv"), "Zemský archiv v Opavě");
  assert.equal(await field("Signatura"), "Př VIII 18");
  assert.equal(await field("Poznámka"), "inv. č. 9942, pobočka Olomouc");
  assert.equal(await field("Obce"), "Rokytnice");
  await inTop(By.xpath(".//button[@aria-pressed='true' and contains(., 'narození')]"));
  await press("Přidat");
  await inTop(containing("Matrika N Rokytnice 1860–1904", "h3"));

  // tatáž kniha podruhé: nabídne se ta, která už v rodokmenu je
  await newSource();
  await paste(PAGE);
  await press("Použít ji");
  await closed(1);
  await inTop(containing("Matrika N Rokytnice 1860–1904", "h3"));

  // citace z jiného archivu přepne archiv; vlastní název zůstane
  await press("Nový pramen");
  await (await inTop(By.css('input[placeholder^="např. Matrika"]'))).sendKeys("Moje matrika");
  await press("Vyplnit z webu archivu");
  await paste(CITATION);
  await inTop(By.xpath(".//button[@aria-pressed='true' and contains(., 'Hradci')]"));
  await inTop(containing("Celé období knihy v textu není"));
  await press("Vyplnit");
  await closed(1);
  await new Promise((r) => setTimeout(r, 500));
  assert.equal(await field("Název"), "Moje matrika");
  assert.equal(await field("Signatura"), "3095");
  assert.equal(await field("Obce"), "Zhoř, Svinná");
  await press("Zrušit");
  await closed(1);

  // Acta Publica: bez záložky s podrobnostmi chybí obce, s ní je pramen celý
  await newSource();
  await paste(BRNO);
  await inTop(By.xpath(".//button[@aria-pressed='true' and contains(., 'Acta Publica')]"));
  await inTop(containing("Obce v textu nejsou"));
  await paste(BRNO + BRNO_DETAILS);
  await inTop(By.xpath(".//dd[contains(., 'Rašovice')]"));
  assert.equal((await (await dialogs()).at(-1).findElements(containing("Obce v textu nejsou"))).length, 0);
  await press("Vyplnit");
  await closed(1);
  assert.equal(await field("Název"), "Matrika N Rašovice 1784–1833");
  assert.equal(await field("Původce"), "Křižanovice");
  assert.equal(await field("Signatura"), "12756");
});
