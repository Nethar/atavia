// Údaj k ověření: zaškrtnutí u události na kartě, otazník u data a přehled v nabídce Přehledy.
import { test } from "node:test";
import { assert, By, click, containing, driver, el, gone, Key, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const editor = "//div[contains(@class,'card-editor')]";
const summary = By.xpath(`${editor}//button[contains(@class,'summary')][.//span[normalize-space(.)='Narození']]`);
const birth = `${editor}//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='Narození']]`;
const mark = By.xpath(`${birth}//label[contains(@class,'verify')]/input`);
const items = () => driver.findElements(By.css("[data-panel] .items button"));

test("značka k ověření na kartě a v přehledu", async () => {
  await newTreeWithPerson();
  await menu("Přehledy", "K ověření");
  await el(containing("Na ověření nic nečeká."));

  await click(summary);
  await (await el(By.xpath(`${birth}//input[contains(@class,'date')]`))).sendKeys("20.1.1870", Key.TAB);
  await click(mark);
  await el(containing("Na ověření čeká 1 údaj."));
  const list = await items();
  assert.equal(list.length, 1);
  assert.match(await list[0].getText(), /Jan Testovací[\s\S]*Narození\s*20\.1\.1870/);

  // sbalená událost má u data otazník
  await click(By.xpath(`${birth}//button[contains(@class,'toggle')]`));
  assert.equal(await (await el(By.css(".event.summary .when .verify-mark"))).getText(), "?");

  // bydliště má místo zaškrtávátka tlačítko ?
  await click(By.xpath("//div[@data-kind='residence']//button[contains(@class,'link')]"));
  await driver.switchTo().activeElement().sendKeys("Tábor", Key.TAB);
  await click(By.css("[data-kind='residence'] button.verify"));
  await el(containing("Na ověření čekají 2 údaje."));

  // ověřeno: údaj z přehledu zmizí
  await click(summary);
  await click(mark);
  await el(containing("Na ověření čeká 1 údaj."));
  await gone(By.css(".event.summary .verify-mark"));
  await click(By.css("[data-kind='residence'] button.verify"));
  await el(containing("Na ověření nic nečeká."));
});
