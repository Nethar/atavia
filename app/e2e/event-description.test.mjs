// Poznámka k události: prázdná je jen odkaz „+ poznámka“, vyplněná je vidět; u úmrtí je připravená
// příčina. Syntetická data.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, Key, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
const event = (kind) => `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='${kind}']]`;
const summary = (kind) => By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='${kind}']]`);
const collapse = (kind) => click(By.xpath(`${event(kind)}//button[@title='Sbalit na jeden řádek']`));
const field = (kind) => By.xpath(`${event(kind)}//*[@data-description]//textarea`);
const link = (kind, text) => By.xpath(`${event(kind)}//button[normalize-space(.)='+ ${text}']`);
const count = async (by) => (await driver.findElements(by)).length;
const saved = async () => {
  await el(byText("✓ Uloženo", "div"));
  await driver.sleep(900);
};

test("popis se otevře odkazem s kurzorem v políčku, uloží se a vyplněný zůstane vidět", async () => {
  await newTreeWithPerson();
  await click(summary("Narození"));
  await el(link("Narození", "poznámka"));
  assert.equal(await count(field("Narození")), 0);
  await click(link("Narození", "poznámka"));
  await el(field("Narození"));
  await driver.wait(() => driver.executeScript("return !!document.activeElement.closest('[data-description]')"), 5000, "kurzor je v popisu");
  assert.equal(await count(link("Narození", "poznámka")), 0, "druhý popis se nenabízí");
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
  await el(link("Narození", "poznámka"));
  assert.equal(await count(field("Narození")), 0);
});

test("otevřený popis zůstane u své události, když nad ní přibude jiná", async () => {
  await click(summary("Úmrtí"));
  await click(link("Úmrtí", "poznámka"));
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
  await el(link("Úmrtí", "poznámka"));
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
  await el(By.xpath(`${editor}//div[contains(concat(' ',@class,' '),' event ')][.//input[contains(@class,'kind')]]//*[@data-description]//textarea`));
});

test("sčítání lidu jde přidat vícekrát a vlastní událost téhož názvu zůstane vlastní", async () => {
  await newTreeWithPerson();
  const add = async (value) =>
    driver.executeScript(
      "const s = arguments[0]; s.value = arguments[1]; s.dispatchEvent(new Event('change', { bubbles: true }))",
      await el(By.css(".card-editor .events select")),
      value,
    );
  const census = By.xpath(event("Sčítání lidu"));
  const names = By.xpath(`${editor}//div[contains(concat(' ',@class,' '),' event ')]//input[contains(@class,'kind')]`);
  for (const year of ["1910", "1921"]) {
    await add("census");
    await driver.wait(async () => (await count(census)) === 1, 5000, "řádek sčítání");
    const date = await el(By.xpath(`${event("Sčítání lidu")}//input[contains(@class,'date')]`));
    await date.click();
    await type(year, Key.TAB);
    await saved();
    await collapse("Sčítání lidu");
    await gone(census);
  }
  assert.equal(await count(summary("Sčítání lidu")), 2);

  // název psaný ručně: políčko nezmizí, ani když se rozepsaný text shoduje s kódem druhu
  await add("__custom");
  await (await el(names)).click();
  await type("census");
  await driver.sleep(300);
  assert.equal(await count(names), 1, "políčko s názvem zmizelo při psaní");
  await type(" 1930", Key.TAB);
  assert.equal(await (await el(names)).getAttribute("value"), "census 1930");
  // označit skriptem: Ctrl po zkratce v testu zůstává stisknutý a písmena by spouštěla zkratky
  await driver.executeScript("arguments[0].focus(); arguments[0].select()", await el(names));
  await type("Sčítání lidu", Key.TAB, "1930", Key.TAB);
  await saved();
  assert.equal(await (await el(names)).getAttribute("value"), "Sčítání lidu");
  assert.equal(await count(summary("Sčítání lidu")), 2);
});

const type = (...keys) => driver.actions().sendKeys(...keys).perform();

test("poznámka může mít víc řádků, políčko s ní roste a text se uloží celý", async () => {
  await newTreeWithPerson();
  await click(summary("Narození"));
  await click(link("Narození", "poznámka"));
  const note = await el(field("Narození"));
  await driver.wait(() => driver.executeScript("return document.activeElement === arguments[0]", note), 5000, "kurzor je v poznámce");
  const one = (await note.getRect()).height;
  await type("dvojče", Key.ENTER, "předčasně", Key.ENTER, "pokřtěn doma");
  assert.ok((await note.getRect()).height > one * 1.8, "políčko vyrostlo");
  await type(Key.TAB);
  await saved();
  await collapse("Narození");
  await click(summary("Narození"));
  assert.equal(await (await el(field("Narození"))).getAttribute("value"), "dvojče\npředčasně\npokřtěn doma");
});

test("poznámka napovídá texty, které už v rodokmenu jsou", async () => {
  const fill = async (kind, ...keys) => {
    await click(summary(kind));
    await click(link(kind, "poznámka"));
    await el(field(kind));
    await driver.sleep(200);
    await type(...keys);
  };
  await click(By.xpath(`${event("Narození")}//*[@data-description]//button`));
  await click(link("Narození", "poznámka"));
  await driver.sleep(200);
  await type("Úřední zápis", Key.TAB);
  await saved();
  await driver.executeScript(
    `let l = document.getElementById('sg-desc-death');
     if (!l) { l = document.createElement('datalist'); l.id = 'sg-desc-death'; document.body.append(l); }
     for (const v of ['náhle zemřel', 'zemřel v nemocnici']) l.append(new Option(v, v));`,
  );
  await fill("Úmrtí", "zemr");
  const offers = By.xpath(`${event("Úmrtí")}//*[@role='option']`);
  await driver.wait(async () => (await count(offers)) === 2, 5000, "nabídka dvou textů");
  await type(Key.ARROW_DOWN, Key.ENTER);
  await gone(offers);
  assert.equal(await (await el(field("Úmrtí"))).getAttribute("value"), "zemřel v nemocnici");
});
