// Průchod celým programem nad vygenerovaným rodokmenem, část 1: nabídky Soubor a Úpravy
// a všechny druhy stromu. Každá funkce z nabídek se otevře a zavře, strom se přepne
// do všech druhů. Po každém kroku nesmí v okně zůstat chyba skriptu ani hláška o chybě.
// Další nabídky projdou smoke-rodokmen.test.mjs a smoke-prehledy.test.mjs.
import { test } from "node:test";
import { assert, By, byText, click, driver, Key, settled, treeLook, useApp } from "./helpers.mjs";
import { finish, openGenerated, problems, walkMenus } from "./smoke-common.mjs";

useApp();

test("nabídky Soubor a Úpravy a všechny stromy nad vygenerovaným rodokmenem bez chyby", { timeout: 300000 }, async () => {
  await openGenerated();
  // lišta se v okně výchozí šířky vejde (zalomí se), nic nepřetéká mimo okno
  const overflow = await driver.executeScript(
    "const h = document.querySelector('header'); return [h.scrollWidth, h.clientWidth, document.documentElement.scrollWidth, innerWidth]",
  );
  assert.ok(overflow[0] <= overflow[1] && overflow[2] <= overflow[3], `lišta přetéká: ${overflow}`);

  // všechny funkce z nabídek, i z podnabídek (Importovat …)
  const found = await walkMenus(["Soubor", "Úpravy"]);

  await click(byText("Strom", "button"));
  for (const kind of ["Předci", "Potomci", "Příbuzenstvo", "Rodina"]) {
    const buttons = await driver.findElements(byText(kind, "button"));
    if (!buttons.length) {
      found.push(`strom: chybí tlačítko ${kind}`);
      continue;
    }
    await buttons[0].click();
    await settled();
    found.push(...(await problems(`strom ${kind}`)));
    // nabídka předků se zavře, orientace je v panelu Nastavení stromu
    await driver.actions().sendKeys(Key.ESCAPE).perform();
    await treeLook();
    for (const dirLabel of ["Na šířku", "Na výšku"]) {
      const b = await driver.findElements(byText(dirLabel, "button"));
      if (b.length) {
        await b[0].click();
        await settled();
        found.push(...(await problems(`strom ${kind} ${dirLabel}`)));
      }
    }
  }
  assert.ok((await driver.findElements(By.css("svg g.node"))).length > 1, "strom má osoby");
  // prázdné a desetinné pole počtu generací nesmí skončit chybou
  await (await driver.findElements(byText("Předci", "button")))[0].click();
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  for (const value of ["", "2.5"]) {
    const input = await driver.findElement(By.css('input[aria-label="Generace předků"]'));
    await input.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE, value);
    await settled();
    found.push(...(await problems(`generace předků „${value}“`)));
  }

  assert.deepEqual(found, []);
  await finish();
});
