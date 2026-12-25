// Popis události: prázdný je jen odkaz „+ popis“, vyplněný je vidět; u úmrtí je připravená
// příčina. Syntetická data.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, Key, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
const event = (kind) => `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='${kind}']]`;
const summary = (kind) => By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='${kind}']]`);
const collapse = (kind) => click(By.xpath(`${event(kind)}//button[@title='Sbalit na jeden řádek']`));
const field = (kind) => By.xpath(`${event(kind)}//*[@data-description]/input`);
const link = (kind, text) => By.xpath(`${event(kind)}//button[normalize-space(.)='+ ${text}']`);
const count = async (by) => (await driver.findElements(by)).length;
const saved = async () => {
  await el(byText("✓ Uloženo", "div"));
  await driver.sleep(900);
};

test("popis se otevře odkazem s kurzorem v políčku, uloží se a vyplněný zůstane vidět", async () => {
  await newTreeWithPerson();
  await click(summary("Narození"));
  await el(link("Narození", "popis"));
  assert.equal(await count(field("Narození")), 0);
  await click(link("Narození", "popis"));
  await el(field("Narození"));
  await driver.wait(() => driver.executeScript("return !!document.activeElement.closest('[data-description]')"), 5000, "kurzor je v popisu");
  assert.equal(await count(link("Narození", "popis")), 0, "druhý popis se nenabízí");
  await driver.actions().sendKeys("dvojče", Key.TAB).perform();
  await saved();
  await collapse("Narození");
  assert.match(await (await el(summary("Narození"))).getAttribute("textContent"), /dvojče/);
  await click(summary("Narození"));
  assert.equal(await (await el(field("Narození"))).getAttribute("value"), "dvojče");
});

test("vymazaný popis nezmizí pod rukama, až po sbalení události", async () => {
  await (await el(field("Narození"))).sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE, Key.TAB);
  await driver.sleep(1500);
  assert.equal(await count(field("Narození")), 1);
  await collapse("Narození");
  await click(summary("Narození"));
  await el(link("Narození", "popis"));
  assert.equal(await count(field("Narození")), 0);
});

test("otevřený popis zůstane u své události, když nad ní přibude jiná", async () => {
  await click(summary("Úmrtí"));
  await click(link("Úmrtí", "popis"));
  await el(field("Úmrtí"));
  await driver.executeScript(
    "const s = arguments[0]; s.value = 'confirmation'; s.dispatchEvent(new Event('change', { bubbles: true }))",
    await el(By.css(".card-editor .events select")),
  );
  await el(By.xpath(event("Biřmování")));
  assert.equal(await count(field("Biřmování")), 0);
  assert.equal(await count(field("Úmrtí")), 1);
  await click(By.xpath(`${event("Úmrtí")}//*[@data-description]//button`));
  await gone(field("Úmrtí"));
  await el(link("Úmrtí", "popis"));
});

test("u úmrtí je připravená příčina a druhá se nabídne až po jejím odebrání", async () => {
  const cause = By.xpath(`${event("Úmrtí")}//*[@data-detail][.//span[normalize-space(.)='příčina']]//button`);
  assert.equal(await count(cause), 1);
  assert.equal(await count(link("Úmrtí", "příčina")), 0);
  await click(cause);
  await gone(cause);
  await click(link("Úmrtí", "příčina"));
  await el(cause);
});

test("vlastní událost má popis otevřený rovnou", async () => {
  await driver.executeScript(
    "const s = arguments[0]; s.value = '__custom'; s.dispatchEvent(new Event('change', { bubbles: true }))",
    await el(By.css(".card-editor .events select")),
  );
  await el(By.xpath(`${editor}//div[contains(concat(' ',@class,' '),' event ')][.//input[contains(@class,'kind')]]//*[@data-description]/input`));
});
