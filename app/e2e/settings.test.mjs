// Oddíly funkcí v okně Nastavení: předvyplnění příjmení, meze kontroly údajů, řazení ID, kontrola pravopisu.
import { after, test } from "node:test";
import { assert, byText, click, containing, driver, el, gone, inModal, newTreeWithPerson, By, Key, settingsField, useApp } from "./helpers.mjs";

const CLEAR =
  "localStorage.removeItem('surnameRules'); localStorage.removeItem('checkLimits'); localStorage.removeItem('otherSettings')";

// nastavení zůstávají v úložišti programu, nesmí ovlivnit další soubory testů ani při chybě
// (zapsáno před useApp, aby úklid proběhl před ukončením programu)
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
  // WebKit zapisuje úložiště na disk se zpožděním; před ukončením programu se počká
  await new Promise((r) => setTimeout(r, 2500));
});

useApp();

async function openSettings() {
  await click(By.css("button[title='Nastavení']"));
  await el(By.css("[aria-modal]"));
}

async function saveSettings() {
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
}

/** Prvek okna podle id, posunutý do viditelné části (oddíly jsou pod sebou). */
async function field(id) {
  return settingsField(id);
}

/** Příjmení předvyplněné v okně pro přidání matky. */
async function motherSurname() {
  await click(byText("+ Přidat matku", "button"));
  await el(By.css("[aria-modal]"));
  const value = await (await inModal(By.css('input[placeholder="Příjmení"]'))).getAttribute("value");
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));
  return value;
}

test("nastavení příjmení, mezí kontroly a řazení ID se uloží a použijí", async () => {
  await driver.executeScript(CLEAR);
  await newTreeWithPerson();
  assert.equal(await motherSurname(), "Testovací");

  await openSettings();
  await click(By.id("settings-tab-names"));
  await el(containing("Příjmení nových příbuzných", "h3"));
  await (await field("surname-rule-parents")).click();
  const maxAge = await field("limit-max-age");
  await maxAge.clear();
  await maxAge.sendKeys("90");
  await (await field("other-id-alphabetical")).click();
  await saveSettings();

  const stored = await driver.executeScript(
    "return [localStorage.getItem('surnameRules'), localStorage.getItem('checkLimits'), localStorage.getItem('otherSettings')]",
  );
  assert.equal(JSON.parse(stored[0]).parents, false);
  assert.equal(JSON.parse(stored[1]).max_age, 90);
  assert.equal(JSON.parse(stored[2]).idAlphabetical, true);
  assert.equal(await motherSurname(), "");

  // nová mez věku platí hned v kontrole formuláře nové osoby
  await click(byText("+ Přidat otce", "button"));
  await el(By.css("[aria-modal]"));
  await (await inModal(By.css("input.date"))).sendKeys("1800", Key.TAB);
  // úmrtí se otevře odkazem s kurzorem v datu; upozornění se ukáže až po opuštění políčka
  await (await inModal(byText("+ Úmrtí", "button"))).click();
  await driver.actions().sendKeys("1895", Key.TAB).perform();
  await el(containing("dožila víc než 90 let", "*"));
  await (await inModal(byText("Zrušit", "button"))).click();
  await gone(By.css("[aria-modal]"));

  // nastavení se uloží i při zavření klávesou Esc; Vrátit výchozí meze vrátí 120 let
  await openSettings();
  await (await field("surname-rule-parents")).click();
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
  assert.equal(await motherSurname(), "Testovací");
  await openSettings();
  await field("limit-max-age");
  const reset = await inModal(byText("Vrátit výchozí meze", "button"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", reset);
  await reset.click();
  await saveSettings();
  const limits = await driver.executeScript("return localStorage.getItem('checkLimits')");
  assert.equal(JSON.parse(limits).max_age, 120);

});

test("kontrola pravopisu jde vypnout a zase zapnout pro všechna pole", async () => {
  // skutečný stav pole (dědí se z <html>), ne jen uložená volba
  const checked = () =>
    driver.executeScript(`
      return ["input", "textarea"].map((tag) => {
        const e = document.body.appendChild(document.createElement(tag));
        const on = e.spellcheck;
        e.remove();
        return on;
      });
    `);
  const before = await checked();

  await openSettings();
  const box = await field("other-spellcheck");
  assert.equal(await box.isSelected(), true);
  await box.click();
  await saveSettings();
  assert.deepEqual(await checked(), [false, false]);

  // po novém načtení okna volba platí dál
  await driver.navigate().refresh();
  // Nastavení se dá otevřít až po načtení rodokmenu: úvodní obrazovka před ním má vlastní tlačítko a zmizí i s oknem
  await el(containing("Testovací", "button"), 20000);
  assert.deepEqual(await checked(), [false, false]);

  await openSettings();
  await (await field("other-spellcheck")).click();
  await saveSettings();
  assert.deepEqual(await checked(), before);
});

test("obsah záložek Nastavení se vejde do okna (nesahá k pravému okraji)", async () => {
  await openSettings();
  for (const g of ["look", "names", "cardTree", "checks", "other"]) {
    await click(By.id(`settings-tab-${g}`));
    // prvky, které přesahují vnitřní okraj okna (u všech záložek, i skrytých)
    const wide = await driver.executeScript(`
      const body = document.querySelector("[aria-modal] .body");
      const right = body.getBoundingClientRect().right - parseFloat(getComputedStyle(body).paddingRight);
      return [...body.querySelectorAll("*")]
        .filter((e) => e.getBoundingClientRect().right > right + 0.5)
        .map((e) => (e.id || e.tagName) + " +" + Math.round(e.getBoundingClientRect().right - right));
    `);
    assert.deepEqual(wide, [], `záložka ${g}`);
  }
  await saveSettings();
});
