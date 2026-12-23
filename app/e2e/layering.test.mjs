// Co leží nad čím: otevřená nabídka lišty zakryje táhlo seznamu osob a nápis „Uloženo“
// na kartě zůstane uvnitř svého oddílu. Syntetická data.
import { test } from "node:test";
import { assert, By, driver, el, Key, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

test("otevřená nabídka lišty leží nad táhlem seznamu osob", async () => {
  await newTreeWithPerson();
  const splitter = await el(By.css(".splitter"));
  const s = await splitter.getRect();
  const x = s.x + s.width / 2;
  // nabídku, která táhlo přesahuje (podle šířky okna to může být kterákoli)
  const tops = await driver.findElements(By.xpath("//*[@role='menubar']//button[contains(@class,'top')]"));
  let checked = false;
  for (const top of tops) {
    await top.click();
    const drop = await el(By.css(".menubar .drop"));
    const d = await drop.getRect();
    if (d.x < x && d.x + d.width > x) {
      // nad táhlem je položka nabídky, ne táhlo
      const inside = await driver.executeScript(
        "const e = document.elementFromPoint(arguments[0], arguments[1]); return !!e && !!e.closest('.menubar .drop');",
        x,
        d.y + d.height / 2,
      );
      assert.ok(inside, "táhlo seznamu osob prosvítá otevřenou nabídkou");
      checked = true;
    }
    // zavřít klikem mimo nabídku (přes otevřenou nabídku jde klik na pozadí)
    await driver.executeScript("document.querySelector('[role=menubar] ~ .backdrop')?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))");
    if (checked) break;
  }
  assert.ok(checked, "žádná nabídka nepřesahuje táhlo seznamu osob");
});

test("nápis Uloženo na kartě nepřesahuje rámeček oddílu", async () => {
  const given = await el(By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']"));
  await given.sendKeys("a", Key.TAB);
  const status = await el(By.xpath("//div[contains(@class,'card-editor')]//div[contains(@class,'status')][contains(., 'Uloženo')]"));
  const r = await status.getRect();
  const section = await driver.executeScript("return arguments[0].closest('section').getBoundingClientRect().toJSON();", status);
  assert.ok(r.y >= section.y, `nápis (${r.y}) je nad horním okrajem oddílu (${section.y})`);
  assert.ok(r.x + r.width <= section.x + section.width, "nápis přesahuje pravý okraj oddílu");
});

test("okno samo se kolečkem neposouvá, ani nad horní lištou", async () => {
  const header = await el(By.css("header"));
  try {
    await driver.actions().scroll(0, 0, 0, 2000, header).perform();
  } catch {
    // ovladač bez kolečka (WebKitWebDriver): aspoň že okno posouvat nejde
    const overflow = await driver.executeScript("return getComputedStyle(document.documentElement).overflow;");
    assert.equal(overflow, "hidden");
  }
  const scrolled = await driver.executeScript(
    "return [document.scrollingElement.scrollTop, document.documentElement.scrollTop, document.body.scrollTop, window.scrollY];",
  );
  assert.deepEqual(scrolled, [0, 0, 0, 0], "okno se posunulo");
});
