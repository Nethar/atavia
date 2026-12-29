// Přidání osoby do zobrazení: dvojklik v seznamu, místo kliknutí místní nabídky,
// nový box vždy ve viditelné části plochy a bez překrytí.
import { test } from "node:test";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, newTreeWithPerson, useApp, newEmptyTree } from "./helpers.mjs";

useApp();

const count = async (css) => (await driver.findElements(By.css(css))).length;

/** Obdélníky boxů na obrazovce. */
async function boxes() {
  return driver.executeScript(
    "return [...document.querySelectorAll('.views svg g.node')].map((g) => { const r = g.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom]; })",
  );
}

async function addPerson(given) {
  await click(byText("+ Přidat partnera", "button")).catch(async () => {
    await click(containing("Přidat partnera", "button"));
  });
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys(given);
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

test("přidání osoby do zobrazení dvojklikem a na místo kliknutí", async () => {
  await newTreeWithPerson();
  for (const g of ["Anna", "Berta", "Cecílie"]) {
    await click(containing("Testovací Jan", "button"));
    await addPerson(g);
  }

  await newEmptyTree("Přidávání");

  // plocha se po načtení přizpůsobí oknu; klik před tím by mířil jinam
  const canvas = await el(By.css(".views svg[data-ready]"));
  const rect = await driver.executeScript("const r = document.querySelector('.views svg').getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom];");

  // místní nabídka v levém horním rohu plochy (prázdné zobrazení): box se objeví tam
  await driver.actions().move({ origin: canvas, x: -Math.round((rect[2] - rect[0]) / 2) + 120, y: -Math.round((rect[3] - rect[1]) / 2) + 80 }).contextClick().perform();
  await click(byText("Přidat osobu…", "button"));
  await modal();
  await driver.actions().doubleClick(await inModal(By.css("ul li button"))).perform();
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => (await count("svg g.node")) === 1, 5000);
  const added = await driver.executeScript(
    "const g = document.querySelector('.views svg g.node.selected'); const r = g.getBoundingClientRect(); return [r.left, r.top];",
  );
  assert.ok(added[0] < rect[0] + 300 && added[1] < rect[1] + 250, `box není u místa kliknutí: ${added}`);

  // tlačítkem a dvojklikem v seznamu (bez potvrzovacího tlačítka), třikrát doprostřed
  for (let i = 2; i <= 4; i++) {
    await click(byText("+ Osoba…", "button"));
    await modal();
    const first = await inModal(By.css("ul li button"));
    await driver.actions().doubleClick(first).perform();
    await gone(By.css("[aria-modal]"));
    await driver.wait(async () => (await count("svg g.node")) === i, 5000);
  }
  // všechny boxy jsou vidět a nepřekrývají se
  const b = await boxes();
  for (const [l, t, r, bt] of b) assert.ok(l >= rect[0] && t >= rect[1] && r <= rect[2] && bt <= rect[3], `box mimo plochu: ${[l, t, r, bt]}`);
  for (let i = 0; i < b.length; i++)
    for (let j = i + 1; j < b.length; j++) {
      const [p, q] = [b[i], b[j]];
      assert.ok(p[2] <= q[0] || q[2] <= p[0] || p[3] <= q[1] || q[3] <= p[1], "boxy se překrývají");
    }

});

test("znovu rozmístit: partneři v jedné řadě, nic se nepřekrývá, jeden krok Zpět", async () => {
  // zobrazení z předchozího testu: Jan a jeho tři partnerky
  const before = await boxes();
  await click(byText("Znovu rozmístit", "button"));
  await driver.wait(async () => {
    const b = await boxes();
    return b.length === 4 && b.every((r) => Math.abs(r[1] - b[0][1]) < 2);
  }, 5000, "partneři nejsou v jedné řadě");
  const b = await boxes();
  for (let i = 0; i < b.length; i++)
    for (let j = i + 1; j < b.length; j++) {
      const [p, q] = [b[i], b[j]];
      assert.ok(p[2] <= q[0] || q[2] <= p[0] || p[3] <= q[1] || q[3] <= p[1], "boxy se překrývají");
    }
  await click(By.css('button[title^="Zpět:"]'));
  await driver.wait(async () => {
    const a = await boxes();
    return a.some((r) => Math.abs(r[1] - a[0][1]) >= 2) === before.some((r) => Math.abs(r[1] - before[0][1]) >= 2);
  }, 5000, "Zpět nevrátilo rozmístění");

  await click(By.css("[data-view=card]"));
});
