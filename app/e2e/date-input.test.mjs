// Kalendář u pole data ve formuláři osoby: přesné datum i v dávných letech,
// psaní rukou zůstává. Syntetická data.
import { test } from "node:test";
import { assert, By, click, containing, driver, el, gone, inModal, Key, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

test("kalendář u data ve formuláři nové osoby", async () => {
  await newTreeWithPerson();
  await click(containing("Přidat dítě", "button"));
  await modal();
  const date = await inModal(By.css("input.date"));

  await date.sendKeys("okolo 1850");

  // kalendář se otevře na roce z pole a jde v něm vybrat i datum z 16. století
  await (await inModal(By.css("button.date-pick"))).click();
  const year = await inModal(By.css(".picker input.year"));
  assert.equal(await year.getAttribute("value"), "1850");
  await year.sendKeys(Key.chord(Key.CONTROL, "a"));
  await year.sendKeys(Key.BACK_SPACE);
  await year.sendKeys("1523");
  await (await inModal(By.css(".picker select"))).sendKeys("březen");
  await (await inModal(By.xpath(".//div[contains(@class,'picker')]//button[contains(@class,'day') and normalize-space(.)='12']"))).click();
  await gone(By.css(".picker"));
  // upřesnění z pole („okolo“) zůstane, štítek „přesně“ ho odebere; kalendář se zavře
  // hned a datum do pole zapíše až po rozboru v jádru, proto se na hodnotu čeká
  await driver
    .wait(async () => (await date.getAttribute("value")) !== "okolo 1850", 5000)
    .catch(() => {});
  assert.equal(await date.getAttribute("value"), "okolo 12.3.1523");
  await (await inModal(By.xpath(".//button[contains(@class,'chip') and normalize-space(.)='přesně']"))).click();
  assert.equal(await date.getAttribute("value"), "12.3.1523");
  // 12. 3. 1523 (gregoriánsky počítáno) bylo pondělí
  await inModal(By.xpath(".//span[contains(@class,'weekday') and normalize-space(.)='pondělí']"));

  // Escape zavře jen kalendář, formulář zůstane otevřený
  await (await inModal(By.css("button.date-pick"))).click();
  await el(By.css(".picker"));
  await (await el(By.css(".picker select"))).sendKeys(Key.ESCAPE);
  await gone(By.css(".picker"));
  await el(By.css("[aria-modal]"));
});

test("pod polem data je vidět, jak mu program rozumí, a štítky upřesnění", async () => {
  if (!(await driver.findElements(By.css("[aria-modal] input.date"))).length) await click(containing("Přidat dítě", "button"));
  await modal();
  const date = await inModal(By.css("input.date"));
  const retype = async (text) => {
    await date.sendKeys(Key.chord(Key.CONTROL, "a"));
    await date.sendKeys(Key.BACK_SPACE);
    await date.sendKeys(text);
  };
  await date.click();
  await retype("1890");
  await el(containing("Rozumím: rok 1890"));
  const chip = (name) => inModal(By.xpath(`.//button[contains(@class,'chip') and normalize-space(.)=${JSON.stringify(name)}]`));
  await (await chip("okolo")).click();
  assert.equal(await date.getAttribute("value"), "okolo 1890");
  await el(containing("Rozumím: rok 1890, přibližně"));
  await (await chip("mezi")).click();
  assert.equal(await date.getAttribute("value"), "mezi 1890 a ");
  await date.sendKeys("1895");
  await el(containing("někdy v rozmezí 1890 až 1895"));
  // nečitelná číslice: rozpětí možných dnů, štítky by zápis přepsaly, proto zmizí
  await retype("28.4.19x5");
  await el(containing("nejdříve 28. dubna 1905, nejpozději 28. dubna 1995"));
  await gone(By.css(".chip:not(.verify)"));
  // nesmysl: červená hláška s příklady, štítky upřesnění zmizí (neověřené zůstane)
  await retype("31.2.1890");
  await el(containing("neexistuje"));
  await retype("za Rakouska");
  await el(containing("nerozumí"));
  await gone(By.css(".chip:not(.verify)"));
});
