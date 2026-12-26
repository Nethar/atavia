// Kontrola údajů při psaní: rozepsané datum nevyvolá upozornění, ukáže se až po opuštění
// políčka a políčko, ve kterém uživatel je, při tom zůstane na místě. Syntetická data.
import { test } from "node:test";
import { assert, By, click, containing, driver, el, gone, Key, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
const event = (kind) => `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='${kind}']]`;
const open = async (kind) => {
  const summary = await driver.findElements(By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='${kind}']]`));
  if (!summary.length) return;
  // v nízkém okně by řádek mohl zůstat pod přilepeným záhlavím karty
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", summary[0]);
  await summary[0].click();
};
const count = async (css) => (await driver.findElements(By.css(css))).length;
const WARNINGS = ".card-editor .warnings, .card-editor .warning, .card-editor .problem, .card-editor input.bad";
const top = () => driver.executeScript("return document.activeElement.getBoundingClientRect().top");
const width = (e) => driver.executeScript("return arguments[0].offsetWidth", e);

test("upozornění až po opuštění políčka, bez poskočení karty", async () => {
  await newTreeWithPerson();
  await open("Narození");
  await (await el(By.xpath(`${event("Narození")}//input[contains(@class,'date')]`))).sendKeys("25.9.1939", Key.TAB);
  // dítě narozené 1960: úmrtí před jeho narozením je upozornění nahoře nad kartou
  await click(containing("Přidat dítě", "button"));
  await (await el(By.css('[aria-modal] input[placeholder="Jméno"]'))).sendKeys("Karel");
  await (await el(By.css("[aria-modal] input.date"))).sendKeys("1960", Key.TAB);
  await click(By.xpath("//*[@aria-modal]//button[normalize-space(.)='Přidat']"));
  await gone(By.css("[aria-modal]"));

  await open("Úmrtí");
  const death = await el(By.xpath(`${event("Úmrtí")}//input[contains(@class,'date')]`));
  await death.click();
  const before = { top: await top(), width: await width(death) };
  // zlomek bodu (posun stránky na Windows se zaokrouhluje) není vidět; řádek textu ano
  const stays = async (what) => {
    const moved = (await top()) - before.top;
    assert.ok(Math.abs(moved) < 1, `${what} (posun ${moved})`);
    assert.equal(await width(death), before.width, what);
  };
  for (const part of ["1.", "6.", "1", "9", "4"]) {
    await death.sendKeys(part);
    // déle než prodleva kontroly (0,3 s), kratší než pauza, po které se pole ozve (2 s)
    await new Promise((r) => setTimeout(r, 600));
    assert.equal(await count(WARNINGS), 0, `při psaní „${await death.getAttribute("value")}“ nic nevaruje`);
    await stays("pole se při psaní nehýbe");
  }
  // delší pauza: pole samo řekne, co je na datu divné, karta se dál nehýbe
  await el(By.css(".card-editor .problem"));
  assert.equal(await count(".card-editor .warnings, .card-editor .warning"), 0);
  await stays("pole se nehýbe ani po upozornění");

  await death.sendKeys("5");
  await gone(By.css(".card-editor .problem"));

  await death.sendKeys(Key.TAB);
  const next = await top();
  await el(By.css(".card-editor .warnings"));
  assert.ok(Math.abs((await top()) - next) <= 1, "další políčko zůstalo na místě");

  // oprava data: upozornění zmizí a událost zůstane rozbalená
  await death.click();
  await death.sendKeys(Key.END, Key.BACK_SPACE, Key.BACK_SPACE, "85", Key.TAB);
  await gone(By.css(".card-editor .warnings"));
  await el(By.xpath(`${event("Úmrtí")}//input[contains(@class,'date')]`));
});
