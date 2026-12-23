// Údaj k ověření: štítek „neověřené“ pod polem data, slovo u data na kartě a přehled v nabídce Přehledy.
import { test } from "node:test";
import { assert, By, click, containing, driver, el, gone, Key, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
const summary = By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='Narození']]`);
const birth = `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='Narození']]`;
const date = By.xpath(`${birth}//input[contains(@class,'date')]`);
const mark = By.xpath(`${birth}//button[contains(@class,'chip')][contains(@class,'verify')]`);
/** Odchod z pole data: teprve tím se změna na kartě uloží. */
const leave = () => driver.switchTo().activeElement().sendKeys(Key.TAB);
const note = By.xpath(`${birth}//*[contains(@class,'verify-note')]//input`);
const chip = (text) => By.xpath(`${birth}//button[contains(@class,'chip')][normalize-space(.)='${text}']`);
const items = () => driver.findElements(By.css("[data-panel] .items button"));

test("značka k ověření na kartě a v přehledu", async () => {
  await newTreeWithPerson();
  await menu("Přehledy", "K ověření");
  await el(containing("Na ověření nic nečeká."));

  await click(summary);
  // u prázdné události se štítek nenabízí, u vyplněné je vypnutý
  await click(date);
  assert.equal((await driver.findElements(mark)).length, 0);
  await (await el(date)).sendKeys("20.1.1870");
  assert.equal(await (await el(mark)).getAttribute("aria-pressed"), "false");
  // zapnutí štítku zavře nabídku a kurzor skočí do „Co ověřit“, takže se dá hned psát
  await click(mark);
  await el(note);
  await gone(mark);
  await driver.switchTo().activeElement().sendKeys("datum je jen podle tety");
  assert.equal(await (await el(note)).getAttribute("value"), "datum je jen podle tety");
  await leave();
  await el(containing("Na ověření čeká 1 údaj."));
  await el(By.xpath("//*[@data-panel]//*[contains(@class,'note')][contains(.,'podle tety')]"));
  const list = await items();
  assert.equal(list.length, 1);
  assert.match(await list[0].getText(), /Jan Testovací[\s\S]*Narození\s*20\.1\.1870/);

  // „okolo“ jde s „neověřené“ spojit, žádný ze štítků druhý nezruší
  await click(date);
  await click(chip("okolo"));
  assert.match(await (await el(date)).getAttribute("value"), /^okolo/);
  assert.equal(await (await el(mark)).getAttribute("aria-pressed"), "true");
  await click(chip("přesně"));
  assert.equal(await (await el(mark)).getAttribute("aria-pressed"), "true");
  // vypnutí nechá kurzor v datu a nabídku otevřenou
  await click(mark);
  await gone(note);
  assert.match(await driver.switchTo().activeElement().getAttribute("class"), /\bdate\b/);
  assert.equal(await (await el(mark)).getAttribute("aria-pressed"), "false");
  await click(mark);
  await gone(mark);

  // sbalená událost má u data slovo
  await click(By.xpath(`${birth}//button[contains(@class,'toggle')]`));
  assert.equal(await (await el(By.css(".event.summary .verify-mark"))).getText(), "neověřené");

  // u bydliště bez data stačí vyplněné místo; uložení při přechodu do data řádek neposune a nabídka u data zůstane
  await click(By.xpath("//div[@data-kind='residence']//button[contains(@class,'link')]"));
  await driver.switchTo().activeElement().sendKeys("Tábor");
  await driver.executeScript("document.querySelector(\"[data-kind='residence'] input.date\").focus()");
  await driver.sleep(1200);
  await click(By.css("[data-kind='residence'] .chip.verify"));
  await gone(By.css("[data-kind='residence'] .chip.verify"));
  assert.match(await driver.switchTo().activeElement().getAttribute("class"), /\bwhat\b/);
  await leave();
  await el(containing("Na ověření čekají 2 údaje."));

  // ověřeno: křížek ve značce zruší jen značku, událost zůstane
  await click(summary);
  assert.equal((await driver.findElements(By.xpath(`${birth}//*[contains(@class,'verify-mark')]`))).length, 0);
  await click(By.xpath(`${birth}//*[contains(@class,'verify-note')]//button`));
  await el(containing("Na ověření čeká 1 údaj."));
  await gone(By.xpath(`${birth}//*[contains(@class,'verify-note')]`));
  assert.equal(await (await el(date)).getAttribute("value"), "20.1.1870");
  await click(By.css("[data-kind='residence'] .verify-note button"));
  await el(containing("Na ověření nic nečeká."));
  assert.equal(await (await el(By.css("[data-kind='residence'] input.main"))).getAttribute("value"), "Tábor");
});
