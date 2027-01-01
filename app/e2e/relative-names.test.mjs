// Okno rychlého přidání příbuzného: u ženy řádek „rozená“ pro rodné příjmení,
// u bydliště je první pole místo (ne datum). Data jsou syntetická.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

test("přidání matky s rodným příjmením a otce s bydlištěm", async () => {
  await newTreeWithPerson();

  await click(byText("+ Přidat matku", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Marie");
  assert.match(await (await inModal(By.css("[data-birth-surname] .born"))).getText(), /rozená/);
  await (await inModal(By.css('[data-birth-surname] input[placeholder="Rodné příjmení"]'))).sendKeys("Adamová");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));

  await click(byText("+ Přidat otce", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Josef");
  const more = await inModal(By.xpath(".//select[option[.='+ Přidat událost…']]"));
  await driver.executeScript(
    "const s = arguments[0]; s.value = [...s.options].find((o) => o.text === 'Bydliště').value; s.dispatchEvent(new Event('change', { bubbles: true }))",
    more,
  );
  const place = await inModal(By.css('input[data-main="place"]'));
  assert.equal(await place.getAttribute("placeholder"), "Místo");
  await place.sendKeys("Zhoř");
  await driver.sleep(500);
  assert.equal((await driver.findElements(By.css("[aria-modal] .warning"))).length, 0);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // matka v seznamu s rodným příjmením (přidaní rodiče jsou manželé, proto „provd.“), otec s bydlištěm na kartě
  await el(containing("Adamová Marie provd. Testovací", "button"));
  await click(containing("Testovací Josef", "button"));
  await el(containing("Josef Testovací", "h1"));
  await el(containing("Zhoř"));
});

test("„provd.“ až u ženy s manželstvím, na kartě i v seznamu", async () => {
  await click(containing("Adamová Marie", "button"));
  await el(containing("Marie Adamová", "h1"));
  await el(By.xpath("//*[@data-name='married'][normalize-space(.)='provd. Testovací']"));

  // změna svazku na Partneři a zpět se projeví na kartě i v řádku seznamu
  for (const [kind, short] of [["partners", "pozd."], ["married", "provd."]]) {
    await click(byText("upravit", "button"));
    await modal();
    await (await inModal(By.css(`label.kind option[value="${kind}"]`))).click();
    await (await inModal(byText("Zavřít", "button"))).click();
    await gone(By.css("[aria-modal]"));
    await el(By.xpath(`//*[@data-name='married'][normalize-space(.)='${short} Testovací']`));
    await el(containing(`Adamová Marie ${short} Testovací`, "button"));
  }
});
