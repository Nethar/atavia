// Fotky, dokumenty a soubory: vložení, úpravy, přiřazení další osobě, uložení na disk,
// odebrání se Zpět, portrét z fotky a správce souborů s přepojením chybějícího souboru.
// Systémové dialogy pro výběr souborů nejdou ovládat, cesty se podstrčí přes window.
import { test } from "node:test";
import {
  mkdtempSync,
  readFileSync,
  renameSync,
  writeFileSync,
  existsSync,
} from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, modal, useApp, menu, newTree } from "./helpers.mjs";

useApp();

// Nejmenší platný obrázek PNG 1×1 (syntetická data).
const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
);
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-media-"));
const photo = path.join(dir, "svatba 1920.png");
writeFileSync(photo, PNG);

// Hledání jen uvnitř okna (XPath od „//“ by hledal v celém dokumentu).
const inside = (locator) => By.xpath("." + locator.value);
const pick = (paths) =>
  driver.executeScript("window.__mediaPick = arguments[0]", paths);
// Prvek v okně, až se objeví (obsah oken se načítá asynchronně, na Windows pomaleji).
const inModalWait = (locator, timeout = 10000) =>
  driver.wait(async () => {
    try {
      return await inModal(locator);
    } catch (e) {
      if (
        e.name === "NoSuchElementError" ||
        e.name === "StaleElementReferenceError"
      )
        return false;
      throw e;
    }
  }, timeout);
// Klik na prvek v okně; když se okno mezi nalezením a kliknutím překreslí
// (na Windows se obsah načítá pomaleji), najde ho znovu.
async function clickIn(locator) {
  for (let attempt = 0; ; attempt++) {
    try {
      await (await inModalWait(locator)).click();
      return;
    } catch (e) {
      if (e.name !== "StaleElementReferenceError" || attempt >= 3) throw e;
    }
  }
}
const saveTo = (p) =>
  driver.executeScript("window.__mediaSave = arguments[0]", p);
const closeModal = async (label = "Zavřít") => {
  await clickIn(inside(byText(label, "button")));
  await gone(By.css("[aria-modal]"));
};

test("nový rodokmen s dvěma osobami", async () => {
  await newTree();
  await modal();
  await (
    await inModalWait(By.css('input[placeholder="Jméno"]'))
  ).sendKeys("Jan");
  await (
    await inModalWait(By.css('input[placeholder="Příjmení"]'))
  ).sendKeys("Fotograf");
  await clickIn(inside(byText("Přidat", "button")));
  await gone(By.css("[aria-modal]"));
  await click(byText("+ Přidat otce", "button"));
  await (
    await inModalWait(By.css('input[placeholder="Jméno"]'))
  ).sendKeys("Josef");
  await clickIn(inside(byText("Přidat", "button")));
  await gone(By.css("[aria-modal]"));
  await el(containing("Jan Fotograf", "h1"));
  await el(containing("Zatím žádné fotky ani dokumenty"));
});

test("vložení fotky k osobě", async () => {
  await pick([photo]);
  await click(byText("+ Vložit…", "button"));
  await modal();
  const title = await inModalWait(By.css('input[aria-label="Název"]'));
  assert.equal(await title.getAttribute("value"), "svatba 1920");
  const year = await inModalWait(By.css('input[aria-label="Rok"]'));
  assert.equal(
    await year.getAttribute("value"),
    "1920",
    "rok se předvyplní z názvu souboru",
  );
  await title.clear();
  await title.sendKeys("Svatba");
  await clickIn(inside(byText("Vložit", "button")));
  await gone(By.css("[aria-modal]"));
  await el(containing("Fotky a dokumenty (1)", "h2"));
  const img = await el(By.css("section.media img"));
  await driver.wait(
    async () =>
      (await driver.executeScript("return arguments[0].naturalWidth", img)) > 0,
    5000,
  );
  await el(containing("Svatba, 1920"));
});

test("detail: komentář, přiřazení další osobě, uložení na disk", async () => {
  await click(containing("Svatba, 1920", "button"));
  await modal();
  const comment = await inModalWait(By.css("textarea"));
  await comment.sendKeys("Kostel sv. Jakuba");
  await clickIn(inside(byText("+ Přiřadit další osobě", "button")));
  await clickIn(inside(containing("Josef", "button")));
  await clickIn(inside(byText("Přiřadit", "button")));
  await el(containing("Osoby (2)"));

  const target = path.join(dir, "kopie.png");
  await saveTo(target);
  await clickIn(inside(byText("Uložit na disk…", "button")));
  await driver.wait(() => existsSync(target), 5000);
  assert.deepEqual(readFileSync(target), PNG);

  // zavřením se uloží komentář
  await closeModal();
  await el(
    By.xpath(
      "//section[contains(@class,'media')]//*[normalize-space(.)='👥 2']",
    ),
  );
  await click(containing("Svatba, 1920", "button"));
  const saved = await inModalWait(By.css("textarea"));
  assert.equal(await saved.getAttribute("value"), "Kostel sv. Jakuba");
  await closeModal();
});

test("odebrání od osoby a Zpět", async () => {
  await click(containing("Svatba, 1920", "button"));
  await clickIn(inside(containing("Odebrat od osoby Jan", "button")));
  await gone(By.css("[aria-modal]"));
  await el(containing("Zatím žádné fotky ani dokumenty"));
  await click(By.css('button[title^="Zpět:"]'));
  await el(containing("Fotky a dokumenty (1)", "h2"));
});

test("portrét z fotky v rodokmenu", async () => {
  await click(byText("Upravit", "button"));
  await modal();
  await clickIn(inside(byText("Z fotek v rodokmenu…", "button")));
  await clickIn(By.css('button.tile[title="Svatba, 1920"]'));
  await click(byText("Použít celou fotku", "button"));
  await (
    await inModalWait(inside(byText("Vrátit původní", "button")))
  ).isDisplayed();
  await clickIn(inside(byText("Zavřít", "button")));
  await gone(By.css("[aria-modal]"));
  await el(By.css('section.person .portrait img[src*="media"]'));
});

test("portrét v záhlaví karty: nabídka Odebrat, Zpět a výběr z fotek", async () => {
  await driver.executeScript(
    `localStorage.setItem("cardEditInline", "1");
     window.dispatchEvent(new StorageEvent("storage", { key: "cardEditInline" }));`,
  );
  // portrét je jen v záhlaví, ve formuláři na kartě už není
  await el(By.css(".card-editor"));
  assert.equal((await driver.findElements(By.css(".card-editor .portrait-editor"))).length, 0);
  const portrait = By.css('section.person .portrait img[src*="media"]');
  await el(portrait);
  // nabídka portrétu umí i kopírování
  await click(By.css("section.person .portrait-button"));
  await click(By.xpath("//div[@role='menu']//button[normalize-space(.)='Kopírovat do schránky']"));
  await el(containing("Zkopírováno do schránky"));
  await click(By.css("section.person .portrait-button"));
  await click(By.xpath("//div[@role='menu']//button[normalize-space(.)='Odebrat']"));
  await gone(portrait);
  // po uložení se data karty načtou znovu: portrét se nesmí vrátit
  await driver.sleep(1500);
  assert.equal((await driver.findElements(portrait)).length, 0, "portrét se po uložení vrátil");
  await click(By.css('button[title^="Zpět:"]'));
  await el(portrait);
  // bez portrétu iniciály, nabídka nabídne výběr z fotek
  await click(By.css("section.person .portrait-button"));
  await click(By.xpath("//div[@role='menu']//button[normalize-space(.)='Odebrat']"));
  await el(By.css("section.person .portrait .initials"));
  await click(By.css("section.person .portrait-button"));
  await click(By.xpath("//div[@role='menu']//button[normalize-space(.)='Z fotek v rodokmenu…']"));
  await clickIn(By.css('button.tile[title="Svatba, 1920"]'));
  await click(byText("Použít celou fotku", "button"));
  await gone(By.css("[aria-modal]"));
  await el(portrait);
  await driver.executeScript(
    `localStorage.setItem("cardEditInline", "0");
     window.dispatchEvent(new StorageEvent("storage", { key: "cardEditInline" }));`,
  );
});

test("správce souborů: odkazovaný soubor chybí a přepojí se", async () => {
  const linked = path.join(dir, "matrika.pdf");
  writeFileSync(linked, "%PDF-1.4 syntetický");
  await menu("Rodokmen", "Fotky a soubory");
  await clickIn(inside(byText("Tabulka", "button")));
  await el(containing("Svatba", "td"));

  await pick([linked]);
  await clickIn(inside(byText("Vložit soubory…", "button")));
  await clickIn(By.xpath(".//label[contains(., 'Jen odkaz')]/input"));
  await clickIn(inside(byText("Vložit", "button")));
  await el(containing("matrika", "td"));

  // řazení podle názvu a podle roku (bez roku na konci); volba zůstane i po zavření okna
  const first = async () => (await inModalWait(By.css("tbody tr:first-child"))).getText();
  const firstIs = (name) =>
    driver.wait(async () => {
      try {
        return (await first()).includes(name);
      } catch (e) {
        if (e.name !== "StaleElementReferenceError") throw e;
        return false;
      }
    }, 10000, `první má být ${name}`);
  // po vložení se seznam načítá znovu
  await firstIs("matrika");
  await clickIn(inside(containing("Rok", "th/button")));
  await firstIs("Svatba");
  await closeModal();
  await menu("Rodokmen", "Fotky a soubory");
  await firstIs("Svatba");

  // soubor se přesune: zavřít a znovu otevřít správce, aby se stav načetl
  const moved = path.join(dir, "matrika-presunuta.pdf");
  renameSync(linked, moved);
  await closeModal();
  await menu("Rodokmen", "Fotky a soubory");
  await clickIn(inside(containing("Chybějící soubory", "button")));
  await clickIn(inside(containing("matrika", "td")));
  await el(containing("Soubor chybí:"));
  await pick([moved]);
  await clickIn(inside(byText("Najít soubor…", "button")));
  await el(containing("Odkaz: "));
  await clickIn(inside(byText("Uložit do rodokmenu", "button")));
  await el(containing("uloženo v rodokmenu"));
  // zavření detailu vrátí seznam, kde už soubor nechybí
  await clickIn(inside(byText("Zavřít", "button")));
  await el(containing("Fotky a soubory v rodokmenu", "h2"));
  await gone(containing("Chybějící soubory", "button"));
  await closeModal();
});
