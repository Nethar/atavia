// Prameny bez opisování: nový pramen si rozsah (N, období) doplní z názvu, výřezy z matriky se
// vloží ⌘V / Ctrl+V do okna zápisu (víc stránek), z prvního řádku textu se vyplní strana,
// tentýž zápis se vybere z rodokmenu a událost bez pramene na kartě nabídne „Hledej v…“.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, modal, menu, newTreeWithPerson, useApp } from "./helpers.mjs";
import { button, chosenSource, fact, field, imageFolder, inTop, openRow, pasteImage, pickPhotos, pickSource, press, recordRows, saveRecord, waitPhotos, waitRows, windowsLeft } from "./records.mjs";

useApp();

const second = imageFolder("paste")("strana 2.png");
const TITLE = "Matrika N Zhoř 1843–1890";
const addEvent = async (kind, date) => {
  await (await inTop(By.xpath(".//select[option[normalize-space(.)='+ Přidat událost…']]"))).sendKeys(kind);
  await (await driver.findElements(By.css("[aria-modal] input.date"))).at(-1).sendKeys(date);
  await (await driver.findElements(By.css('[aria-modal] input[placeholder="Místo"]'))).at(-1).sendKeys("Zhoř");
};

test("výřezy z matriky, text zápisu a nabídka pramene", async () => {
  await newTreeWithPerson();
  await click(byText("Upravit", "button"));
  await modal();
  await addEvent("Narození", "3.2.1860");

  // první pramen: rozsah se doplní z názvu
  await press("+ Pramen");
  await pickSource("+ Nová kniha");
  await (await inTop(By.css("input.title"))).sendKeys(TITLE);
  await inTop(By.xpath(".//button[@aria-pressed='true' and contains(., 'narození')]"));
  const from = await inTop(By.css('input[placeholder="od roku"]'));
  await driver.wait(async () => (await from.getAttribute("value")) === "1843", 5000, "období se z názvu nedoplnilo");
  await el(containing("Atavia doplnila políčka z názvu"));
  assert.equal(await (await inTop(By.css('input[placeholder^="např. Mirotice"]'))).getAttribute("value"), "Zhoř");
  // název, který uživatel napsal, změna roku nepřepíše
  const title = await inTop(By.css("input.title"));
  const to = await inTop(By.css('input[placeholder="do roku"]'));
  const setTo = async (y) => {
    await to.clear();
    await to.sendKeys(y);
  };
  await setTo("1892");
  await driver.sleep(500);
  assert.equal(await title.getAttribute("value"), TITLE);
  await setTo("1890");
  await press("Uložit");
  await windowsLeft(2);

  // „upravit“ u vybraného pramene; bez názvu ho Atavia složí z rozsahu
  await press("upravit");
  const editTitle = await inTop(By.css("input.title"));
  assert.equal(await editTitle.getAttribute("value"), TITLE);
  await driver.executeScript("const i = arguments[0]; i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true }));", editTitle);
  await press("Uložit");
  await windowsLeft(2);
  assert.equal(await chosenSource(), TITLE);

  // výřez ze schránky a druhá stránka ze souboru
  await pasteImage(await inTop(By.css("[data-drop-target=record]")));
  await waitPhotos(1);
  await pickPhotos(second);
  await waitPhotos(2);

  // text zápisu: z prvního řádku se vyplní strana
  await press("+ Text zápisu");
  await (await inTop(By.css("textarea"))).sendKeys(`${TITLE}, sign. 3095, pag. 75, snímek 79, rok 1860\nJméno dítěte: Jan`);
  await (await inTop(By.xpath(".//p[contains(., 'Z prvního řádku')]/button[normalize-space(.)='Vyplnit']"))).click();
  assert.equal(await (await field("Strana")).getAttribute("value"), "pag. 75, snímek 79");
  await saveRecord();
  await waitRows((r) => r.length === 1 && r[0][0] === TITLE && r[0][1] === "pag. 75, snímek 79 · 2 fotky" && r[0][2], "řádek zápisu nesedí");
  // podržení myši nad náhledem ukáže fotku zvětšenou, odjetí myší ji schová
  await driver.actions().move({ origin: await inTop(By.css(".record .thumb")) }).perform();
  await el(By.css(".hover-preview img"));
  await driver.actions().move({ x: 5, y: 5 }).perform();
  await gone(By.css(".hover-preview"));

  // křest bez pramene, aby bylo co nabídnout
  await addEvent("Křest", "4.2.1860");
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));

  // karta: pramen se stranou, dva náhledy a první řádek textu
  await el(containing(`${TITLE}, pag. 75, snímek 79`));
  assert.equal((await driver.findElements(By.css(".citation .thumbs button.img"))).length, 2);
  await el(containing("sign. 3095, pag. 75"));

  // u křtu: Hledej v… a přidání pramene jedním kliknutím
  await el(containing("Hledej v:"));
  await click(byText("Přidat jako pramen", "button"));
  await gone(containing("Hledej v:"));
  await driver.wait(async () => (await driver.findElements(By.css(".citation button.open"))).length === 2, 10000, "pramen se ke křtu nepřidal");

  // tentýž zápis jinde: „vybrat z rodokmenu…“ převezme pramen, stranu, fotky i text
  await click(byText("Upravit", "button"));
  await modal();
  await waitRows((r) => r.length === 2, "zápisy ve formuláři nesedí");
  const adds = await driver.findElements(By.xpath("//*[@aria-modal]//button[normalize-space(.)='+ Pramen']"));
  await adds[1].click();
  await press("vybrat z rodokmenu…");
  await (await inTop(By.xpath(".//button[contains(@class,'entry')][contains(., 'pag. 75, snímek 79')]"))).click();
  await windowsLeft(2);
  assert.equal(await chosenSource(), TITLE);
  await waitPhotos(2);
  assert.equal(await (await fact("Narození 3.2.1860")).isSelected(), true, "původní údaj má zůstat zaškrtnutý");
  await saveRecord();
  await waitRows((r) => r.length === 3 && r.filter((x) => x[1].includes("stejný zápis")).length === 2, "zápis není u obou údajů");
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));

  // správa pramenů: sdílený zápis je jedna položka se dvěma údaji
  await menu("Rodokmen", "Prameny…");
  await (await inTop(By.xpath(`.//li/button[contains(., '${TITLE}')]`))).click();
  const record = await inTop(By.xpath(".//li[contains(@class,'record')][.//strong[normalize-space(.)='pag. 75, snímek 79']]"));
  assert.match(await record.getText(), /narození, křest/);
  assert.equal((await driver.findElements(By.css("li.record"))).length, 2);
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));

  // osamostatněný zápis: změna platí jen u jednoho údaje
  await click(byText("Upravit", "button"));
  await modal();
  await waitRows((r) => r.filter((x) => x[1].includes("stejný zápis")).length === 2, "sdílený zápis se nenačetl");
  await openRow((await recordRows()).findIndex((r) => r[1].includes("stejný zápis")));
  await press("Osamostatnit zápis");
  const page = await field("Strana");
  await page.clear();
  await page.sendKeys("pag. 76");
  await saveRecord();
  await waitRows((r) => r.length === 3 && !r.some((x) => /stejný zápis|i u dalších/.test(x[1])) && r.some((x) => x[1].startsWith("pag. 76")) && r.some((x) => x[1].startsWith("pag. 75")), "zápis se neosamostatnil");
  await inTop(button("Zavřít"));
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
});

test("snímky u pramenů nejsou mezi nepoužitými soubory", async () => {
  await menu("Rodokmen", "Fotky a soubory");
  await el(containing("Fotky a soubory v rodokmenu", "h2"));
  await inTop(By.xpath(".//td[contains(., 'snímek u')]"));
  const unused = await driver.findElements(By.xpath(".//button[@role='tab'][contains(., 'Nepoužité')]"));
  if (unused.length) await unused[0].click();
  const cited = await driver.findElements(By.xpath(".//td[contains(., 'snímek u')]"));
  assert.equal(cited.length > 0, unused.length === 0, "snímek u zápisu je mezi nepoužitými");
  await press("Zavřít");
  await gone(By.css("[aria-modal]"));
});
