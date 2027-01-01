// Textové akce bez rámečku (+ Vložit…, + Z rodokmenu…): po najetí myší mají podklad a nic se neposune.
import { test } from "node:test";
import { assert, byText, driver, el, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp();

const look = (b) =>
  driver.executeScript(
    "const s = getComputedStyle(arguments[0]), r = arguments[0].getBoundingClientRect(); return { bg: s.backgroundColor, shadow: s.boxShadow, rect: [r.x, r.y, r.width, r.height].join() }",
    b,
  );

test("najetí myší zvýrazní jen jednu akci a nic neposune", async () => {
  await newTreeWithPerson();
  const insert = await el(byText("+ Vložit…", "button"));
  const fromTree = await el(byText("+ Z rodokmenu…", "button"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", insert);
  await driver.actions().move({ origin: fromTree }).perform();
  const idle = await look(insert);
  assert.equal(idle.shadow, "none");
  await driver.actions().move({ origin: insert }).perform();
  const hovered = await look(insert);
  assert.notEqual(hovered.bg, idle.bg);
  assert.notEqual(hovered.shadow, "none");
  assert.equal(hovered.rect, idle.rect);
  assert.equal((await look(fromTree)).shadow, "none");
});
