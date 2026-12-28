// Chyba programu: místo zamrzlého okna hláška s popisem ke zkopírování, zbytek okna běží dál.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-popis-"));
const ged = path.join(dir, "zdroj.ged");
const saved = path.join(dir, "Tajemní Zkušební.atavia");
writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Karel /Zkušební/", "1 SEX M", "1 FAMC @F1@", "1 BIRT", "2 DATE 3 MAY 1890", "2 PLAC Horní Lhota",
    "0 @I2@ INDI", "1 NAME Beata /Zkušební/", "1 SEX F", "1 FAMS @F1@",
    "0 @F1@ FAM", "1 WIFE @I2@", "1 CHIL @I1@",
    "0 TRLR",
  ].join("\n") + "\n",
);

const invoke = (cmd, args = {}) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

after(async () => {
  await driver?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');").catch(() => {});
  await (driver ? invoke("close_tree") : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp({ inlineCard: true });

/** Odpověď příkazu `cmd` se cestou do okna pokazí (`change` je tělo funkce s parametrem data). */
const spoil = (cmd, change) =>
  driver.executeScript(
    `const cmd = arguments[0], change = new Function('data', arguments[1]);
     window.__fetch ??= window.fetch;
     window.fetch = async (url, options) => {
       const response = await window.__fetch(url, options);
       if (!String(url).endsWith('/' + cmd)) return response;
       const data = await response.json();
       change(data);
       return new Response(JSON.stringify(data), { status: response.status, headers: response.headers });
     };`,
    cmd,
    change,
  );
const repair = () => driver.executeScript("window.fetch = window.__fetch;");
const PROBLEM = By.css("[data-problem]");
const report = async () => String(await driver.executeScript("return document.querySelector('[data-problem] textarea').value"));
const person = (name) => click(By.xpath(`//ul[contains(@class,'people')]//button[contains(@data-name, ${JSON.stringify(name)})]`));
/** V popisu nejsou jména, místa, data ani název souboru. */
const anonymous = (text) => assert.doesNotMatch(text, /Karel|Beata|Zkušební|Lhota|1890|Tajemn/i, text);

test("karta, která nejde vykreslit, ukáže hlášku s popisem a ostatní osoby jdou otevřít", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Zkušební' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await person("Beata");
  await el(containing("Beata Zkušební", "h1"));

  await spoil("person_card", "if (data.names[0].given === 'Karel') data.events = null;");
  await person("Karel");
  await el(byText("Tady se něco pokazilo", "h2"));
  await el(containing("Kartu osoby se nepodařilo zobrazit."));
  const text = await report();
  assert.match(text, /^Atavia \d+\.\d+\.\d+, .+jazyk cs$/m);
  assert.match(text, /^Co: nevykreslilo se: karta osoby$/m);
  assert.match(text, /^Chyba: TypeError: /m);
  assert.match(text, /^Stopa:\n {2}\S.* \((chunks|nodes|entry)\/[\w-]+(\.[\w-]+)?\.js:\d+:\d+\)$/m);
  assert.match(text, /^Rodokmen: osob 2, /m);
  assert.match(text, /person_card/);
  anonymous(text);

  // text popisu se ukáže, až když ho uživatel chce vidět
  const area = driver.findElement(By.css("[data-problem] textarea"));
  assert.equal(await area.isDisplayed(), false);
  await click(byText("Co se zkopíruje", "button"));
  assert.equal(await area.isDisplayed(), true);

  // druhá osoba jde otevřít a hláška zmizí
  await person("Beata");
  await el(containing("Beata Zkušební", "h1"));
  await gone(PROBLEM);

  // po opravě pomůže i Zkusit znovu
  await person("Karel");
  await el(byText("Zkusit znovu", "button"));
  await repair();
  await person("Beata");
  await person("Karel");
  await el(containing("Karel Zkušební", "h1"));
});

test("dvakrát stejná položka v seznamu nic nezastaví a zapíše se do popisu", async () => {
  await person("Beata");
  await el(containing("Beata Zkušební", "h1"));
  await spoil("person_card", "if (data.names[0].given === 'Karel') data.parents.push(data.parents[0]);");
  await person("Karel");
  await el(containing("Karel Zkušební", "h1"));
  const shown = async () => (await driver.findElements(By.xpath("//section[contains(@class,'parents')]//button[contains(@class,'chip')][contains(., 'Beata')]"))).length;
  await driver.wait(async () => (await shown()) === 2, 5000, "obě stejné položky se ukážou");
  assert.equal((await driver.findElements(PROBLEM)).length, 0);
  await repair();
  // seznam se dál překresluje
  await person("Beata");
  await el(containing("Beata Zkušební", "h1"));
  await person("Karel");
  await driver.wait(async () => (await shown()) === 1, 5000);
  await click(byText("Nápověda", "button"));
  await click(containing("Nahlásit problém…", "button"));
  await el(PROBLEM);
  assert.match(await report(), /dvakrát stejná položka v seznamu s klíčem .*family_id/);
  await click(By.xpath("//*[@data-problem]//button[normalize-space(.)='Zavřít']"));
});

test("nezachycená chyba ukáže hlášku; bez zásahu uživatele se neopakuje", async () => {
  // událost vyvolaná přímo: odmítnutí ze skriptu testu WebView2 na Windows okně nepředá
  const fail = () =>
    driver.executeScript(
      "const p = Promise.reject(new Error('zkouška')); p.catch(() => {}); window.dispatchEvent(new PromiseRejectionEvent('unhandledrejection', { promise: p, reason: new Error('chyba u osoby Karel Zkušební') }));",
    );
  await fail();
  await el(containing("Poslední krok se možná neprovedl."));
  const text = await report();
  assert.match(text, /^Chyba: Error: chyba u osoby …$/m);
  anonymous(text);
  await click(By.xpath("//*[@data-problem]//button[normalize-space(.)='Zavřít']"));
  await gone(PROBLEM);
  await fail();
  await new Promise((r) => setTimeout(r, 500));
  assert.equal((await driver.findElements(PROBLEM)).length, 0);
});

test("Načíst okno znovu nejdřív uloží rozepsané a vrátí se k rodokmenu", async () => {
  const field = await el(By.xpath("//div[contains(@class,'card-editor')]//input[@placeholder='Jméno']"));
  await field.clear();
  await field.sendKeys("Bohumil");
  await driver.executeScript("window.dispatchEvent(new ErrorEvent('error', { message: 'x', error: new TypeError('zkouška') }));");
  await driver.executeScript("localStorage.setItem('openLastOnStart', 'false'); window.__before = true;");
  await click(byText("Načíst okno znovu", "button"));
  await driver.wait(() => driver.executeScript("return !window.__before && document.readyState === 'complete'"), 15000);
  await el(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name, 'Bohumil')]"), 20000);
  await new Promise((r) => setTimeout(r, 500));
  assert.equal((await driver.findElements(PROBLEM)).length, 0, "běžné načtení okna není pád");
});

test("po pádu jádra se popis nabídne při dalším spuštění, a jen jednou", async () => {
  await invoke("test_crash");
  await driver.navigate().refresh();
  await el(byText("Program minule nečekaně skončil", "h2"));
  const text = await report();
  assert.match(text, /^Chyba: zkušební pád u osoby …$/m);
  assert.match(text, /^Místo v kódu: .*diagnostics\.rs:\d+:\d+, vlákno /m);
  assert.match(text, /^Poslední příkazy jádra: .*test_crash$/m);
  await driver.navigate().refresh();
  await el(By.css("ul.people, .start-buttons"));
  await new Promise((r) => setTimeout(r, 500));
  assert.equal((await driver.findElements(PROBLEM)).length, 0);
});

test("Nápověda › Nahlásit problém ukáže popis rovnou", async () => {
  await click(byText("Nápověda", "button"));
  await click(containing("Nahlásit problém…", "button"));
  await el(By.css("[data-problem='manual'] textarea"));
  assert.match(await report(), /^Co: popis na žádost$/m);
});
