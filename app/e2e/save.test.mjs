// Ukládání: rodokmen z Ancestry 1 (.rodx) se uloží jako .atavia, úpravy se ukládají
// průběžně a po znovuotevření zůstanou; Uložit jako do téhož souboru nic nepokazí.
// Data jsou syntetická.
import { test } from "node:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync, existsSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  assert,
  By,
  byText,
  click,
  containing,
  driver,
  el,
  gone,
  inModal,
  modal,
  useApp,
} from "./helpers.mjs";

useApp();

const inside = (locator) => By.xpath("." + locator.value);
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-save-"));
const legacy = path.join(dir, "stary.rodx");
const saved = path.join(dir, "Nový rodokmen.atavia");

writeFileSync(
  legacy,
  `<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><Version><MajorVersion>1</MajorVersion><MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>
<General><Name>Starý rodokmen</Name><ActivePerson>1</ActivePerson></General><Photos/><Documents/><Files/><Groups/>
<People>
<Person><Number>1</Number><ID>1</ID><FirstName>Václav</FirstName><LastName>Uložený</LastName><Gender>M</Gender><Locked>false</Locked><IsLiving>false</IsLiving><Birth><Date>2.2.1880</Date><Place>Tábor</Place></Birth><Head>false</Head><InsertDate/><LastChange/></Person>
</People><Partnerships/><Trees/></Ancestry>`,
);

/** Volání příkazu programu (jako tlačítko, ale bez systémového okna pro výběr souboru). */
const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

/** Po obnovení okna program otevře naposledy otevřený soubor. */
async function reopen(file, name) {
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: arguments[1] }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    file,
    name,
  );
  await driver.navigate().refresh();
}

test("chybějící naposledy otevřený soubor se nezaloží jako prázdný rodokmen", async () => {
  const missing = path.join(dir, "presunuty.atavia");
  await reopen(missing, "Přesunutý");
  await el(containing("Otevřete rodokmen"));
  // úvodní obrazovka je vidět už před pokusem o otevření; pokus skončil, až soubor zmizí ze seznamu
  await driver.wait(
    async () => !String(await driver.executeScript("return localStorage.getItem('recentFiles')")).includes("presunuty"),
    10000,
    "zmizí ze seznamu naposledy otevřených",
  );
  assert.ok(!existsSync(missing), "soubor se nesmí založit");
});

test("soubor z Ancestry 1 bez osob se ohlásí a nic se neuloží", async () => {
  const empty = path.join(dir, "bez osob.rodx");
  writeFileSync(empty, '<?xml version="1.0"?><Ancestry><General><Name>Bez osob</Name></General><People/></Ancestry>');
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Bez osob' }]));" +
      "localStorage.setItem('openLastOnStart', 'false');",
    empty,
  );
  await driver.navigate().refresh();
  await click(By.css(".recent li button.link"));
  await el(containing("nenašla žádná osoba"));
  await el(containing("Otevřete rodokmen"));
  assert.ok(!existsSync(path.join(dir, "bez osob.atavia")), "prázdný rodokmen se nesmí založit");

  // rodokmen, který by se při ukládání přepsal, zůstane beze změny
  const existing = path.join(dir, "puvodni.atavia");
  writeFileSync(existing, "puvodni obsah");
  assert.match(await invoke("open_tree", { path: empty, password: null, saveTo: existing }), /nenašla žádná osoba/);
  assert.equal(readFileSync(existing, "utf8"), "puvodni obsah");
});

test("rodokmen z Ancestry 1 se uloží, úpravy zůstanou i po znovuotevření", async () => {
  await reopen(legacy, "Starý rodokmen");
  await el(containing("Václav Uložený", "h1"));

  assert.equal(await invoke("save_tree_as", { path: saved }), null);
  assert.ok(existsSync(saved));
  // Uložit jako do téhož, právě otevřeného souboru (na Windows ho nejde přepsat)
  assert.equal(await invoke("save_tree_as", { path: saved }), null);

  await reopen(saved, "Starý rodokmen");
  await el(containing("Václav Uložený", "h1"));
  await click(byText("Upravit", "button"));
  await modal();
  const given = await inModal(By.css('input[placeholder="Jméno"]'));
  await given.clear();
  await given.sendKeys("Vácslav");
  await (await inModal(inside(byText("Zavřít", "button")))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Vácslav Uložený", "h1"));

  // znovu otevřeno ze souboru: úprava v něm je, historie Zpět začíná znovu
  await reopen(saved, "Starý rodokmen");
  await el(containing("Vácslav Uložený", "h1"));
  await el(containing("Tábor"));

  await invoke("close_tree", {});
  await driver.executeScript(
    "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');",
  );
  // na Windows program soubor po zavření ještě chvíli drží: smazání se zkusí znovu
  rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
});
