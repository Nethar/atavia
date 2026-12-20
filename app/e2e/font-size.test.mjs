// Velikost písma: přiblížení celého okna (Normální / Větší / Největší), z Nastavení,
// z nabídky Přehledy a zkratkami Ctrl + / − / 0. Úroveň se pamatuje na počítači.
import { test } from "node:test";
import { By, Key, click, driver, el, gone, inModal, useApp, assert } from "./helpers.mjs";

useApp();

const width = () => driver.executeScript("return window.innerWidth");
const level = () => driver.executeScript("return localStorage.getItem('atavia.fontsize')");
/** Počká, až se okno přiblíží (šířka v CSS pixelech se zmenší). */
async function widthBelow(limit) {
  await driver.wait(async () => (await width()) < limit, 8000, "okno se nepřiblížilo");
}
async function widthAbove(limit) {
  await driver.wait(async () => (await width()) > limit, 8000, "okno se nevrátilo");
}

test("velikost písma jde změnit v Nastavení, v nabídce i zkratkou", async () => {
  const w0 = await width();

  // Nastavení › Vzhled › Větší, uloží se zavřením okna
  await click(By.css("header button[title='Nastavení']"));
  const option = await inModal(By.css("[data-font-option='1']"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' }); arguments[0].click()", option);
  await widthBelow(w0 * 0.9);
  // po přiblížení WebDriver na Linuxu míří myší vedle, proto klik skriptem
  const close = await inModal(By.xpath(".//button[normalize-space(.)='Zavřít']"));
  await driver.executeScript("arguments[0].click()", close);
  await gone(By.css("[aria-modal]"));
  assert.equal(await level(), "1");
  const w1 = await width();
  assert.ok(w1 < w0 * 0.9, `šířka ${w1} není menší než ${w0}`);

  // nabídka Přehledy › Velikost písma › Větší písmo (Největší)
  // po přiblížení WebDriver míří myší vedle, proto se kliká skriptem
  const scriptClick = async (xpath) => driver.executeScript("arguments[0].click()", await driver.wait(() => driver.findElement(By.xpath(xpath)), 10000));
  await scriptClick("//*[@role='menubar']//button[contains(@class,'top')][normalize-space(text()[1])='Přehledy']");
  await scriptClick("//*[@role='menu']/button[@role='menuitem'][normalize-space(.//span[contains(@class,'label')])='Velikost písma']");
  const item = await driver.wait(
    () => driver.findElement(By.xpath("//*[@role='menu']/button[@role='menuitem'][normalize-space(.//span[contains(@class,'label')])='Větší písmo']")),
    10000,
  );
  await driver.executeScript("arguments[0].click()", item);
  await widthBelow(w1 * 0.95);
  assert.equal(await level(), "2");

  // Ctrl + a Ctrl − a Ctrl 0
  const key = (k) => driver.actions().keyDown(Key.CONTROL).sendKeys(k).keyUp(Key.CONTROL).perform();
  await key("-");
  await widthAbove(w1 * 0.95);
  assert.equal(await level(), "1");
  await key("0");
  await widthAbove(w0 * 0.98);
  assert.equal(await level(), null);
  await el(By.css("header"));
});
