// Kompaktní seznam osob: osoba na jednom řádku (jméno vlevo, roky vpravo) jako v Ancestry 1,
// volba v nabídce nad seznamem se pamatuje. Syntetická data.
import { test } from "node:test";
import { assert, By, click, driver, el, useApp } from "./helpers.mjs";
import { familyTree } from "./search-data.mjs";

useApp();

/** Výška řádku osoby a svislé polohy jména a let v něm. */
const row = () =>
  driver.executeScript(`
    const b = document.querySelector("ul.people li:not(.group) button");
    const n = b.querySelector(".name").getBoundingClientRect();
    const d = b.querySelector(".dates").getBoundingClientRect();
    return { h: b.getBoundingClientRect().height, nameTop: n.top, datesTop: d.top, nameLeft: n.left, datesLeft: d.left };
  `);

async function toggleCompact() {
  await click(By.css("button.sort-button"));
  await click(By.css("input[data-compact]"));
  await click(By.css("button.sort-button"));
}

test("kompaktní seznam: osoba na jednom řádku a volba se pamatuje", async () => {
  await familyTree();
  const normal = await row();
  // běžně jsou roky pod jménem
  assert.ok(normal.datesTop > normal.nameTop + 5, JSON.stringify(normal));

  await toggleCompact();
  await el(By.css("ul.people.compact"));
  const compact = await row();
  // jméno a roky na stejném řádku, roky vpravo, řádek nižší
  assert.ok(Math.abs(compact.datesTop - compact.nameTop) < 4, JSON.stringify(compact));
  assert.ok(compact.datesLeft > compact.nameLeft, JSON.stringify(compact));
  assert.ok(compact.h < normal.h - 8, `${compact.h} < ${normal.h}`);
  const saved = await driver.executeScript("return JSON.parse(localStorage.getItem('list')).compact");
  assert.equal(saved, true);

  await toggleCompact();
  await driver.wait(async () => !(await driver.executeScript("return !!document.querySelector('ul.people.compact')")), 5000);
});
