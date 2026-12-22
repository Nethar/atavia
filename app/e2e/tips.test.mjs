// Jednorázové tipy: bublina u stromu se ukáže poprvé, po „Rozumím“ už ne,
// v Tip dne jde tipy znovu zapnout. Prázdný výsledek hledání v seznamu nabídne zrušení.
import { test } from "node:test";
import { assert, By, byText, click, driver, el, gone, inModal, menu, newTreeWithPerson, type, useApp } from "./helpers.mjs";

useApp();

const tip = By.css('[data-tip="tree"]');

test("tip u stromu se ukáže jednou a jde znovu zapnout", async () => {
  await newTreeWithPerson();
  await driver.executeScript("window.__ataviaTips.reset(); window.__ataviaTips.enable()");
  await click(byText("Strom", "button"));
  // druh stromu si program pamatuje z předchozích testů
  await click(By.css('button[data-mode="family"]'));
  const bubble = await el(tip);
  assert.match(await driver.executeScript("return arguments[0].textContent", bubble), /Tip.*Klik osobu označí/s);
  await click(By.css('[data-tip="tree"] button'));
  await gone(tip);
  // po přepnutí jinam a zpět už se neukáže
  await click(byText("Karta osoby", "button"));
  await click(byText("Strom", "button"));
  await driver.sleep(300);
  assert.equal((await driver.findElements(tip)).length, 0);

  await menu("Nápověda", "Tip dne…");
  await (await inModal(byText("Znovu ukázat tipy v oknech", "button"))).click();
  await el(byText("Tipy se znovu ukážou u míst, kterých se týkají.", "p"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(tip);
  await click(By.css('[data-tip="tree"] button'));
  await gone(tip);
});

test("prázdné hledání v seznamu nabídne zrušení", async () => {
  await type(By.css('input[type="search"]'), "žádnátakováosoba");
  await click(byText("Zrušit hledání", "button"));
  await el(By.css("ul.people button[data-id]"));
});
