// Vztah dítěte k rodičům a další rodiče v nabídce pravého tlačítka u rodiče na kartě.
// Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, driver, el, gone, type, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-adoptive-"));
const ged = path.join(dir, "osvojeni.ged");
const saved = path.join(dir, "Osvojeni.atavia");
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Petr /Zkušební/", "1 SEX M", "1 FAMC @F1@",
    "0 @I2@ INDI", "1 NAME Jan /Zkušební/", "1 SEX M", "1 BIRT", "2 DATE 1850", "1 DEAT", "2 DATE 1921", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Marie /Zkušební/", "1 SEX F", "1 FAMS @F1@",
    "0 @F1@ FAM", "1 HUSB @I2@", "1 WIFE @I3@", "1 CHIL @I1@",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');";
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );
const listItem = (name) => By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.), ${JSON.stringify(name)})]`);
const parent = (name) => By.xpath(`//section[contains(@class,'parents')]//button[contains(@class,'chip')][contains(., ${JSON.stringify(name)})]`);
const label = (text) => By.xpath(`//div[contains(@class,'parent-family')]/div[contains(@class,'label')][normalize-space(.)=${JSON.stringify(text)}]`);
const note = (name, text) =>
  By.xpath(`//button[contains(@class,'chip')][contains(., ${JSON.stringify(name)})]//span[contains(@class,'meta')][normalize-space(.)=${JSON.stringify(text)}]`);
const YEARS = "* 1850 † 1921";
const item = (text) => By.xpath(`//div[@role='menu']/button[normalize-space(.)=${JSON.stringify(text)}]`);
async function parentMenu(name) {
  // ne přes actions(): po pravém tlačítku by WebKitWebDriver psal velká písmena jako malá
  await driver.executeScript(
    "const r = arguments[0].getBoundingClientRect();" +
      "arguments[0].dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: r.left + 5, clientY: r.top + 5 }));",
    await el(parent(name)),
  );
}

test("otce a matku jde označit zvlášť", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Osvojeni' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(listItem("Zkušební Petr"), 20000);
  await click(listItem("Zkušební Petr"));
  await parentMenu("Jan Zkušební");
  assert.equal(await (await el(item("vlastní"))).getAttribute("aria-checked"), "true");
  await click(item("adoptivní"));
  // jen otec: matka zůstane vlastní a nadpis rodiny se neukáže
  await el(note("Jan Zkušební", `adoptivní otec · ${YEARS}`));
  await el(note("Marie Zkušební", "matka"));
  assert.equal((await driver.findElements(label("Adoptivní rodina"))).length, 0);
  // na kartě otce je u dítěte „adoptivní syn“, na kartě matky nic
  await click(listItem("Zkušební Jan"));
  await el(note("Petr Zkušební", "adoptivní syn"));
  await click(listItem("Zkušební Marie"));
  await gone(note("Petr Zkušební", "adoptivní syn"));
  await el(By.xpath("//button[contains(@class,'chip')][contains(., 'Petr Zkušební')]"));
  await click(listItem("Zkušební Petr"));
  await parentMenu("Marie Zkušební");
  assert.equal(await (await el(item("vlastní"))).getAttribute("aria-checked"), "true");
  await click(item("adoptivní"));
  await el(label("Adoptivní rodina"));
  await parentMenu("Marie Zkušební");
  await click(item("vlastní"));
  await gone(label("Adoptivní rodina"));
  await parentMenu("Jan Zkušební");
  await click(item("vlastní"));
  await el(note("Jan Zkušební", `otec · ${YEARS}`));
});

test("neověřeného otce ukáže karta dítěte jedním slovem za „otec“", async () => {
  const chip = parent("Jan Zkušební");
  const resize = (width) => driver.manage().window().setRect({ width, height: 800, x: 0, y: 0 });
  // slovo nesmí být oříznuté okrajem boxu
  const visible = () =>
    driver.executeScript(
      "const m = document.querySelector('.parents .mark').getBoundingClientRect(), c = document.querySelector('.parents .chip.marked').getBoundingClientRect(); return m.width > 0 && m.right <= c.right && m.bottom <= c.bottom;",
    );
  await resize(1440);
  const height = (await (await el(chip)).getRect()).height;
  await parentMenu("Jan Zkušební");
  assert.equal(await (await el(item("Neověřeno"))).getAttribute("aria-checked"), "false");
  await click(item("Neověřeno"));
  await el(By.xpath("//button[contains(@class,'chip')][contains(., 'Jan Zkušební')]//span[@class and contains(@class,'lead')][normalize-space(.)='otec · neověřeno']"));
  // matky se to netýká a karta otce se nezvětší
  await el(note("Marie Zkušební", "matka"));
  assert.ok((await (await el(chip)).getRect()).height <= height, "box otce se zvětšil");
  assert.equal(await visible(), true);
  await resize(1280);
  assert.equal(await visible(), true);
  await parentMenu("Marie Zkušební");
  assert.equal(await (await el(item("Neověřeno"))).getAttribute("aria-checked"), "false");
  await driver.executeScript("window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));");
  await parentMenu("Jan Zkušební");
  assert.equal(await (await el(item("Neověřeno"))).getAttribute("aria-checked"), "true");
  // vztah zůstává vlastní
  assert.equal(await (await el(item("vlastní"))).getAttribute("aria-checked"), "true");
  if (process.env.SHOT) writeFileSync(process.env.SHOT, await driver.takeScreenshot(), "base64");
  await click(item("Neověřeno"));
  await el(note("Jan Zkušební", `otec · ${YEARS}`));
});

test("další rodiče: k vlastním přibudou adoptivní", async () => {
  await parentMenu("Jan Zkušební");
  await click(item("Přidat další rodiče…"));
  await type(By.xpath("//*[@aria-modal]//input[@placeholder='Jméno']"), "Josef");
  await click(By.xpath("//*[@aria-modal]//button[normalize-space(.)='Přidat']"));
  await gone(By.css("[aria-modal]"));
  await el(label("Adoptivní rodina"));
  await el(parent("Josef"));
  await el(parent("Jan Zkušební"));
  // druhý rodič se doplní do téže rodiny
  await click(By.xpath("//div[contains(@class,'parent-family')][./div[normalize-space(.)='Adoptivní rodina']]//button[contains(., 'Přidat matku')]"));
  await type(By.xpath("//*[@aria-modal]//input[@placeholder='Jméno']"), "Anna");
  await click(By.xpath("//*[@aria-modal]//button[normalize-space(.)='Přidat']"));
  await gone(By.css("[aria-modal]"));
  await el(By.xpath("//div[contains(@class,'parent-family')][./div[normalize-space(.)='Adoptivní rodina']]//button[contains(@class,'chip')][contains(., 'Anna')]"));
  assert.equal((await driver.findElements(By.css(".parent-family"))).length, 2);
});

test("vedle adoptivního otce jde zapsat neznámého i skutečného vlastního otce", async () => {
  const link = (text) => By.xpath(`//div[contains(@class,'own-father')]//button[normalize-space(.)=${JSON.stringify(text)}]`);
  const unknown = By.xpath("//div[contains(@class,'own-father')]/span[normalize-space(.)='vlastní otec neznámý']");
  // Petr má vlastního otce Jana, takže karta nic nenabízí
  assert.equal((await driver.findElements(By.css(".own-father"))).length, 0);
  await parentMenu("Jan Zkušební");
  await click(item("adoptivní"));
  await el(note("Jan Zkušební", `adoptivní otec · ${YEARS}`));

  await click(link("vlastní otec neznámý"));
  await el(unknown);
  await click(link("zrušit"));
  await gone(unknown);
  await click(link("vlastní otec neznámý"));
  await el(unknown);

  await click(link("+ Přidat vlastního otce"));
  await type(By.xpath("//*[@aria-modal]//input[@placeholder='Jméno']"), "Karel");
  await click(By.xpath("//*[@aria-modal]//button[normalize-space(.)='Přidat']"));
  await gone(By.css("[aria-modal]"));
  await gone(By.css(".own-father"));
  // vlastní otec i matka jsou spolu, adoptivní otec zůstal
  await el(By.xpath("//div[contains(@class,'parent-family')][.//button[contains(@class,'chip')][contains(., 'Karel')]]//button[contains(@class,'chip')][contains(., 'Marie Zkušební')]"));
  await el(note("Jan Zkušební", `adoptivní otec · ${YEARS}`));
});
