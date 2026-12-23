// Prameny bez opisování: nový pramen si rozsah (N, období) doplní z názvu, výřezy z matriky
// se vloží ⌘V / Ctrl+V do rámečku pod pramenem (víc stránek), z prvního řádku přepisu se
// vyplní strana a událost bez pramene na kartě nabídne „Hledej v…“.
// Schránku WebDriver neovládá: vložení se napodobí událostí paste s obrázkem.
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, Key, byText, click, containing, driver, el, gone, modal, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

// Nejmenší platný obrázek PNG 1×1 (syntetická data).
const PNG_BASE64 =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-paste-"));
const second = path.join(dir, "strana 2.png");
// každý vložený obrázek má jiný obsah (bajty za koncem PNG), stejný by se vložil jen jednou
let pasted = 0;
writeFileSync(second, Buffer.concat([Buffer.from(PNG_BASE64, "base64"), Buffer.from("soubor")]));

const top = async () => (await driver.findElements(By.css("[aria-modal]"))).at(-1);
async function inTop(locator, timeout = 10000) {
  return driver.wait(async () => {
    try {
      return await (await top()).findElement(locator);
    } catch (e) {
      if (e.name === "NoSuchElementError" || e.name === "StaleElementReferenceError") return false;
      throw e;
    }
  }, timeout);
}

/** Vloží do prvku obrázek jako ze schránky (událost paste s obrázkem PNG). */
async function pasteImage(target) {
  await driver.executeScript(
    `const bytes = Uint8Array.from([...atob(arguments[1])].map((c) => c.charCodeAt(0)).concat(arguments[2]));
     const dt = new DataTransfer();
     dt.items.add(new File([bytes], "vyrez.png", { type: "image/png" }));
     arguments[0].focus();
     arguments[0].dispatchEvent(new ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true }));`,
    target,
    PNG_BASE64,
    ++pasted,
  );
}

test("výřezy z matriky, přepis a nabídka pramene", async () => {
  await newTreeWithPerson();
  await click(byText("Upravit", "button"));
  await modal();
  await (await inTop(By.xpath(".//select[option[normalize-space(.)='+ Přidat událost…']]"))).sendKeys("Narození");
  await (await inTop(By.css("input.date"))).sendKeys("3.2.1860");
  await (await inTop(By.css('input[placeholder="Místo"]'))).sendKeys("Zhoř");

  // první pramen: rozsah se doplní z názvu
  await (await inTop(By.xpath(".//button[normalize-space(.)='+ Pramen']"))).click();
  await el(containing("Nový pramen", "h2"));
  await (await inTop(By.css('input[placeholder^="např. Matrika"]'))).sendKeys("Matrika N Zhoř 1843–1890");
  await inTop(By.xpath(".//button[@aria-pressed='true' and contains(., 'narození')]"));
  const from = await inTop(By.css('input[placeholder="od roku"]'));
  await driver.wait(async () => (await from.getAttribute("value")) === "1843", 5000, "období se z názvu nedoplnilo");
  await el(containing("Atavia doplnila políčka z názvu"));
  const placesField = await inTop(By.css('input[placeholder^="např. Mirotice"]'));
  assert.equal(await placesField.getAttribute("value"), "Zhoř");
  // název, který uživatel napsal, změna roku nepřepíše
  const title = await inTop(By.css('input[placeholder^="např. Matrika"]'));
  const to = await inTop(By.css('input[placeholder="do roku"]'));
  const setTo = async (y) => {
    await to.clear();
    await to.sendKeys(y);
  };
  await setTo("1892");
  await driver.sleep(500);
  assert.equal(await title.getAttribute("value"), "Matrika N Zhoř 1843–1890");
  await setTo("1890");
  await (await inTop(By.xpath(".//button[normalize-space(.)='Uložit']"))).click();
  await gone(containing("Nový pramen", "h2"));

  // „upravit“ u vybraného pramene; bez názvu ho Atavia složí z rozsahu
  await (await inTop(By.xpath(".//button[normalize-space(.)='upravit']"))).click();
  await el(containing("Upravit pramen", "h2"));
  const editTitle = await inTop(By.css('input[placeholder^="např. Matrika"]'));
  assert.equal(await editTitle.getAttribute("value"), "Matrika N Zhoř 1843–1890");
  await driver.executeScript(
    "const i = arguments[0]; i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true }));",
    editTitle,
  );
  await (await inTop(By.xpath(".//button[normalize-space(.)='Uložit']"))).click();
  await gone(containing("Upravit pramen", "h2"));
  await (await inTop(By.xpath(".//button[normalize-space(.)='upravit']"))).click();
  await el(containing("Upravit pramen", "h2"));
  assert.equal(
    await (await inTop(By.css('input[placeholder^="např. Matrika"]'))).getAttribute("value"),
    "Matrika N Zhoř 1843–1890",
  );
  await (await inTop(By.xpath(".//button[normalize-space(.)='Zrušit']"))).click();
  await gone(containing("Upravit pramen", "h2"));

  // 🗂 otevře správu pramenů rovnou s tímto pramenem
  await (await inTop(By.css('button[title="Otevřít ve správě pramenů"]'))).click();
  await el(containing("Prameny", "h2"));
  const active = await inTop(By.css(".list li button.active"));
  assert.match(await active.getText(), /Matrika N Zhoř 1843–1890/);
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css('[role="dialog"][aria-label="Prameny"]'));

  // rámeček pro výřez: vložení ze schránky a druhá stránka ze souboru
  const zone = await inTop(By.css('[data-drop-target="citation"]'));
  assert.match(await zone.getText(), /Sem vložte výřez z matriky/);
  await pasteImage(zone);
  const thumb = await inTop(By.css('[data-drop-target="citation"] button.img img'));
  // podržení myši nad náhledem ukáže obrázek zvětšený, odjetí myší ho schová
  await driver.actions().move({ origin: thumb }).perform();
  await el(By.css(".hover-preview img"));
  await driver.actions().move({ origin: zone, x: 0, y: 0 }).move({ x: 5, y: 5 }).perform();
  await gone(By.css(".hover-preview"));
  await driver.executeScript("window.__mediaPick = arguments[0]", [second]);
  await (await inTop(By.css('[data-drop-target="citation"] button.more'))).click();
  await driver.wait(
    async () => (await (await top()).findElements(By.css('[data-drop-target="citation"] button.img'))).length === 2,
    10000,
    "druhý výřez se nevložil",
  );
  await inTop(By.xpath(".//span[@class and contains(@class,'no') and normalize-space(.)='2']"));

  // přepis: z prvního řádku se vyplní strana
  await (await inTop(By.xpath(".//button[normalize-space(.)='+ Přepis']"))).click();
  await (await inTop(By.css("textarea[placeholder^='Sem vložte nebo napište přepis']"))).sendKeys(
    "Matrika N Zhoř 1843–1890, sign. 3095, pag. 75, snímek 79, rok 1860\nJméno dítěte: Jan",
  );
  await (await inTop(By.xpath(".//p[contains(., 'Z prvního řádku')]/button[normalize-space(.)='Vyplnit']"))).click();
  const page = await inTop(By.css('input[placeholder^="Strana nebo folio"]'));
  assert.equal(await page.getAttribute("value"), "pag. 75, snímek 79");

  // křest bez pramene, aby bylo co nabídnout
  await (await inTop(By.xpath(".//select[option[normalize-space(.)='+ Přidat událost…']]"))).sendKeys("Křest");
  const dates = await (await top()).findElements(By.css("input.date"));
  await dates.at(-1).sendKeys("4.2.1860");
  const places = await (await top()).findElements(By.css('input[placeholder="Místo"]'));
  await places.at(-1).sendKeys("Zhoř");
  await (await inTop(By.xpath(".//footer//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));

  // karta: pramen se stranou, dva náhledy a první řádek přepisu
  await el(containing("Matrika N Zhoř 1843–1890, pag. 75, snímek 79"));
  assert.equal((await driver.findElements(By.css(".citation .thumbs button.img"))).length, 2);
  await el(containing("sign. 3095, pag. 75"));

  // u křtu: Hledej v… a přidání pramene jedním kliknutím
  await el(containing("Hledej v:"));
  await click(byText("Přidat jako pramen", "button"));
  await gone(containing("Hledej v:"));
  await driver.wait(
    async () => (await driver.findElements(containing("📜 Matrika N Zhoř 1843–1890", "span"))).length >= 2,
    10000,
    "pramen se ke křtu nepřidal",
  );

  // tentýž zápis jinde: „Použít zápis, který už máte“ převezme pramen, stranu, výřezy i přepis
  await click(byText("Upravit", "button"));
  await modal();
  const before = (await (await top()).findElements(By.css(".citation button.img"))).length;
  const reuse = await (await top()).findElements(By.xpath(".//button[normalize-space(.)='📎 Použít zápis, který už máte…']"));
  await reuse.at(-1).click();
  await el(containing("Použít zápis, který už máte", "h2"));
  const entry = await inTop(By.xpath(".//button[contains(@class,'entry')][.//span[contains(., 'pag. 75, snímek 79')]]"));
  assert.match(await entry.getText(), /Narození/);
  assert.equal((await entry.findElements(By.css("img"))).length, 2);
  await entry.click();
  await (await inTop(By.xpath(".//button[normalize-space(.)='Použít']"))).click();
  await gone(containing("Použít zápis, který už máte", "h2"));
  await driver.wait(
    async () => (await (await top()).findElements(By.css(".citation button.img"))).length === before + 2,
    5000,
    "zápis se s výřezy nepřevzal",
  );
  await inTop(By.xpath(".//p[contains(@class,'shared')][contains(., 'Sdílený zápis')]"));
  await (await inTop(By.xpath(".//footer//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));
  // po uložení je zápis sdílený u obou údajů
  await click(byText("Upravit", "button"));
  await modal();
  await driver.sleep(1500);
  const sharedTexts = await driver.executeScript(
    "return [...document.querySelectorAll('.shared')].map((e) => e.textContent.trim())",
  );
  assert.equal(sharedTexts.filter((t) => t.includes("Sdílený zápis u 2 údajů")).length, 2, sharedTexts.join(" | "));
  await (await inTop(By.xpath(".//footer//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));

  // správa pramenů (🗂 na kartě): sdílený zápis je jedna položka se dvěma údaji, jde odpojit
  await click(By.css('.citation button[title="Otevřít ve správě pramenů"]'));
  await el(containing("Prameny", "h2"));
  await inTop(By.xpath(".//*[contains(., 'zápis') and contains(., 'použito u 3 údajů')]"));
  const record = await inTop(By.xpath(".//li[contains(@class,'record')][.//span[contains(., 'sdílený zápis u 2 údajů')]]"));
  assert.equal((await record.findElements(By.css(".where li"))).length, 2);
  await (await record.findElement(By.xpath(".//button[normalize-space(.)='odpojit']"))).click();
  await driver.wait(
    async () => (await (await top()).findElements(By.xpath(".//span[contains(., 'sdílený zápis u')]"))).length === 0,
    5000,
    "zápis se neodpojil",
  );
  await (await inTop(By.xpath(".//footer//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css('[role="dialog"][aria-label="Prameny"]'));
});

test("snímky u pramenů nejsou mezi nepoužitými soubory", async () => {
  await menu("Rodokmen", "Fotky a soubory");
  await el(containing("Fotky a soubory v rodokmenu", "h2"));
  await inTop(By.xpath(".//td[contains(., 'snímek u')]"));
  const unused = await (await top()).findElements(By.xpath(".//button[@role='tab'][contains(., 'Nepoužité')]"));
  if (unused.length) await unused[0].click();
  const cited = await (await top()).findElements(By.xpath(".//td[contains(., 'snímek u')]"));
  assert.equal(cited.length > 0, unused.length === 0, "snímek u zápisu je mezi nepoužitými");
  await (await inTop(By.xpath(".//footer//button[normalize-space(.)='Zavřít']"))).click();
  await gone(By.css("[aria-modal]"));
});
