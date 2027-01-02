// Nápověda › Podpořte Atavii a Zkontrolovat aktualizace.
import { test } from "node:test";
import { By, byText, click, containing, driver, el, gone, inModal, useApp, assert, menu } from "./helpers.mjs";

useApp();

test("Podpořte Atavii", async () => {
  await menu("Nápověda", "Podpořte Atavii");
  await el(containing("Líbí se vám program Atavia?"));
  await el(containing("bez nároku na protiplnění"));
  // QR platba a číslo účtu napsané i přímo (pro platbu bez QR kódu a ze zahraničí)
  await el(By.css("img[alt='QR kód pro platbu']"));
  await el(containing("2100027066/2010"));
  await el(containing("CZ45 2010"));
  await click(byText("500 Kč", "button"));
  await el(By.xpath("//button[@aria-pressed='true' and normalize-space(.)='500 Kč']"));
  // platba v eurech ze zahraničí: QR kód SEPA a IBAN eurového účtu
  await click(byText("€ (EUR)", "button"));
  await el(containing("CZ94 2010 0000 0026 0185 9952"));
  await el(byText("10 €", "button"));
  await el(containing("atavia.cz", "button"));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("po třech měsících se okno připomene samo, pak zase až za tři měsíce", async () => {
  const day = 24 * 60 * 60 * 1000;
  await driver.executeScript(
    `localStorage.setItem("support.reminder", JSON.stringify({ first: Date.now() - ${100 * day} }))`,
  );
  await driver.navigate().refresh();
  await el(containing("Líbí se vám program Atavia?"), 20000);
  const state = await driver.executeScript(`return JSON.parse(localStorage.getItem("support.reminder"))`);
  assert.ok(Date.now() - state.last < day, "datum posledního připomenutí se uložilo");
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  // hned po připomenutí se okno znovu neukáže
  await driver.navigate().refresh();
  await el(byText("Soubor", "button"), 20000);
  await new Promise((r) => setTimeout(r, 5000));
  assert.equal((await driver.findElements(By.css("[aria-modal]"))).length, 0);
});

test("ruční kontrola aktualizací ukáže výsledek", async () => {
  await menu("Nápověda", "Zkontrolovat aktualizace…");
  await el(containing("Nainstalovaná verze"));
  // bez připojení nebo s nejnovější verzí se objeví Zavřít, s novou verzí Později
  // okno se po dokončení kontroly překreslí, takže tlačítko může mezitím zastarat
  const close = By.xpath(
    ".//button[normalize-space(.)='Zavřít' or normalize-space(.)='Později']",
  );
  await driver.wait(async () => {
    try {
      await (await inModal(close)).click();
      return true;
    } catch (e) {
      if (
        e.name === "StaleElementReferenceError" ||
        e.name === "NoSuchElementError"
      )
        return false;
      throw e;
    }
  }, 15000);
  await gone(By.css("[aria-modal]"));
});
