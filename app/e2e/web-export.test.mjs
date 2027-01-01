// Export webu: Tisk a export › Webové stránky, karty Obsah / Soukromí / Vzhled, souhrn a uložení.
import { test } from "node:test";
import { Key, assert, byText, click, containing, driver, el, gone, inModal, newTreeWithPerson, By, useApp, menu } from "./helpers.mjs";

useApp();

test("Okno exportu webu a ochrana soukromí", async () => {
  await newTreeWithPerson();
  // výšku okna sleduje od první chvíle: dopočítaný souhrn a velikost ji nesmí změnit
  await driver.executeScript(`
    window.__heights = [];
    window.__watch = true;
    (function look() {
      const h = document.querySelector("[aria-modal]")?.offsetHeight;
      if (h && h !== window.__heights.at(-1)) window.__heights.push(h);
      if (window.__watch) requestAnimationFrame(look);
    })();
  `);
  await menu("Tisk a export", "Webové stránky…");
  await el(containing("Web bude mít 1 osobu"));
  await el(containing("Jeden soubor k poslání bude mít asi"));
  await driver.sleep(200);
  const heights = await driver.executeScript("window.__watch = false; return window.__heights");
  assert.equal(heights.length, 1, heights.join(" → "));

  // hlavní osoba: dvojklik na jméno v seznamu ji vybere a seznam zavře
  await click(byText("změnit", "button"));
  const row = await inModal(By.css("li button[data-id]"));
  await driver.actions().doubleClick(row).perform();
  await gone(By.css("[aria-modal] li button[data-id]"));
  await inModal(By.xpath(".//div[contains(@class, 'main-person')][contains(., 'Testovac')]"));

  // vyplněný nadpis má plnou barvu textu, i když je v šedém popisku
  const [filled, text] = await driver.executeScript(
    "return [arguments[0], document.body].map((e) => getComputedStyle(e).color)",
    await inModal(By.xpath(".//label[contains(., 'Nadpis webu')]/input")),
  );
  assert.equal(filled, text);

  // kdo na webu bude: podle hlavní osoby, bez ní se nevybírá
  await click(byText("Obsah", "button"));
  const scope = await inModal(By.css('[data-option="scope"]'));
  await scope.sendKeys(Key.END);
  await el(containing("Rodiče a předci partnerů na webu nebudou"));
  await click(byText("zrušit", "button"));
  await driver.wait(async () => !(await scope.isEnabled()), 5000);
  assert.equal(await scope.getAttribute("value"), "everyone");

  // karty Obsah / Soukromí / Vzhled
  await click(byText("Soukromí", "button"));
  // přísnější profil zobrazí datum narození jen u zemřelých
  // poslední profil v nabídce je „Pro veřejnost (velká ochrana)“
  await (await inModal(By.xpath(".//label[contains(., 'Profil')]/select"))).sendKeys(Key.END);
  // tabulka údajů je vidět hned pod profilem a mění se s ním
  await el(By.css('input[aria-label="Narození a křest: jen u zemřelých"]:checked'));

  // žijící osoby vůbec nezveřejnit
  await (await inModal(By.xpath(".//label[contains(., 'vůbec nedávat')]/input"))).click();
  await el(containing("Web bude mít 0 osob"));

  // karta Vzhled: zmenšená úvodní stránka v každém motivu, klik na náhled motiv vybere
  await click(byText("Vzhled", "button"));
  await el(By.css(".theme iframe"));
  const pages = await driver.executeScript("return [...document.querySelectorAll('.theme iframe')].map((f) => f.srcdoc)");
  assert.deepEqual(pages.map((p) => /data-theme="(\w+)"/.exec(p)[1]), ["classic", "garden", "chronicle", "brick", "night"]);
  await click(byText("Noc", "button"));
  await el(By.xpath("//button[@role='radio'][@aria-checked='true'][normalize-space(.)='Noc']"));

  // řazení podle rodného příjmení se dá zapnout (karta Obsah)
  await click(byText("Obsah", "button"));
  const maiden = await inModal(By.xpath(".//label[contains(., 'rodného příjmení')]/input"));
  await maiden.click();
  assert.equal(await maiden.isSelected(), true);

  // snímky pramenů jsou jen na přání; rodokmen bez nich to řekne hned
  const scans = await inModal(By.css('[data-option="scans"]'));
  assert.equal(await scans.isSelected(), false);
  await scans.click();
  await el(containing("Na webu žádné snímky pramenů nebudou"));

  // seznam pramenů také
  const list = await inModal(By.css('[data-option="source-list"]'));
  assert.equal(await list.isSelected(), false);
  await list.click();
  await el(containing("Na webu žádný seznam pramenů nebude"));

  await (await inModal(By.css('button[aria-label="Zavřít"]'))).click();
  await gone(By.css("[aria-modal]"));
});

test("Jeden soubor k poslání", async () => {
  const fs = await import("node:fs");
  const os = await import("node:os");
  const path = await import("node:path");
  const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "atavia-mobil-")), "web-mobil.html");
  // rodokmen s Janem Testovacím zůstal otevřený z předchozího testu
  await menu("Tisk a export", "Webové stránky…");
  await el(containing("Web bude mít 1 osobu"));
  await driver.executeScript(`window.__webSave = ${JSON.stringify(file)}`);
  // jedno tlačítko Uložit… s nabídkou podoby
  await (await inModal(By.xpath(".//button[normalize-space(.)='Uložit…']"))).click();
  await click(By.xpath('//button[@role="menuitem"][normalize-space(.)="Jeden soubor k poslání…"]'));
  await el(containing("uložit do mobilu"));
  const html = fs.readFileSync(file, "utf8");
  assert.match(html, /<section class="page" id="index">/);
  assert.match(html, /<section class="page" id="osoba-\d+">/);
  // nic se nenačítá zvenčí, skript webu (přepínače, filtry) je uvnitř souboru
  assert.doesNotMatch(html, /<script[^>]*\ssrc=/);
  assert.match(html, /<script>[^]*data-view[^]*<\/script>/);
  await click(byText("Hotovo", "button"));
  await gone(By.css("[aria-modal]"));
});

test("Složka s cizími soubory: nabídne se podsložka", async () => {
  const fs = await import("node:fs");
  const os = await import("node:os");
  const path = await import("node:path");
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "atavia-web-"));
  fs.writeFileSync(path.join(dir, "index.html"), "cizí");
  const save = async (folder) => {
    await menu("Tisk a export", "Webové stránky…");
    await el(containing("Web bude mít 1 osobu"));
    await driver.executeScript(`window.__webFolder = ${JSON.stringify(folder)}`);
    await (await inModal(By.xpath(".//button[normalize-space(.)='Uložit…']"))).click();
    await click(By.xpath('//button[@role="menuitem"][normalize-space(.)="Uložit do složky…"]'));
  };
  await save(dir);
  await el(containing("mohl přepsat: index.html"));
  await click(byText("Uložit do nové podsložky „web“", "button"));
  await el(containing("Stránky fungují i bez internetu"));
  assert.equal(fs.readFileSync(path.join(dir, "index.html"), "utf8"), "cizí");
  const web = path.join(dir, "web");
  assert.equal(fs.readdirSync(path.join(web, "osoba")).length, 1);
  await click(byText("Hotovo", "button"));
  await gone(By.css("[aria-modal]"));

  // vlastní web se přepíše bez ptaní
  await save(web);
  await el(containing("Stránky fungují i bez internetu"));
  await click(byText("Hotovo", "button"));
  await gone(By.css("[aria-modal]"));
});

test("Zaheslovaný soubor: bez hesla se neuloží a jméno v něm není", async () => {
  const fs = await import("node:fs");
  const os = await import("node:os");
  const path = await import("node:path");
  const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "atavia-heslo-")), "web-mobil.html");
  await menu("Tisk a export", "Webové stránky…");
  await el(containing("Web bude mít 1 osobu"));
  await driver.executeScript(`window.__webSave = ${JSON.stringify(file)}`);
  const save = async () => {
    await (await inModal(By.xpath(".//button[normalize-space(.)='Uložit…']"))).click();
    await click(By.xpath('//button[@role="menuitem"][normalize-space(.)="Jeden soubor k poslání…"]'));
  };
  await click(byText("Soukromí", "button"));
  await (await inModal(By.css('[data-option="protect"]'))).click();
  await click(byText("Obsah", "button"));
  await save();
  // chybějící heslo: okno se přepne na kartu Soukromí a řekne proč
  await el(containing("aspoň 8 znaků"));
  assert.equal(fs.existsSync(file), false);
  await (await inModal(By.css('input[name="web-password"]'))).sendKeys("modrá kočka letí");
  // název bez hesla je na přání, prázdné políčko znamená nadpis webu
  const named = await inModal(By.css('[data-option="public-name"]'));
  assert.equal(await named.isSelected(), false);
  await named.click();
  assert.ok(await (await inModal(By.css('input[name="public-name"]'))).getAttribute("placeholder"));
  await named.click();
  // zrušené ukládání nic neuloží a okno se vrátí; na malém rodokmenu je tlačítko vidět jen chvíli,
  // stiskne ho proto pozorovatel stránky
  // dokud ukládání běží, okno pod ukazatelem nereaguje
  await driver.executeScript(`
    window.__steps = [];
    const seen = new MutationObserver(() => {
      const line = document.querySelector(".saving [role=status]");
      if (!line) return;
      window.__steps.push(line.textContent);
      window.__inert = !!document.querySelector("[aria-modal] select").closest("[inert]");
      if (window.__cancelSave) {
        window.__cancelSave = false;
        [...document.querySelectorAll("[aria-modal] button")].find((b) => b.textContent.trim() === "Zrušit").click();
      }
    });
    window.__cancelSave = true;
    seen.observe(document.body, { subtree: true, childList: true, characterData: true });
  `);
  await save();
  await driver.wait(async () => (await driver.executeScript("return window.__steps.length")) > 0, 5000);
  await gone(By.css(".saving"));
  assert.equal(await driver.executeScript("return window.__inert"), true);
  assert.equal(await driver.executeScript("return !!document.querySelector('[inert]')"), false);
  await inModal(By.xpath(".//button[normalize-space(.)='Uložit…']"));
  assert.equal(fs.existsSync(file), false);
  await save();
  await el(containing("Soubor je zaheslovaný"), 30000);
  const html = fs.readFileSync(file, "utf8");
  assert.match(html, /<input id="password"/);
  assert.match(html, /name="robots" content="noindex/);
  assert.doesNotMatch(html, /Testovac|modrá/);
  assert.match(html, /<title>Web je chráněný heslem</);
  // kroky, které přijdou naráz, okno ukáže jen posledním z nich, proto se tu nežádá žádný určitý
  const steps = await driver.executeScript("return window.__steps");
  const known = ["Tvořím stránky…", "Načítám fotky a soubory…", "Šifruji…", "Skládám soubor…", "Zapisuji na disk…"];
  assert.ok(steps.length > 1 && steps.every((s) => known.includes(s)), steps.join(" | "));
  await click(byText("Hotovo", "button"));
  await gone(By.css("[aria-modal]"));
});
