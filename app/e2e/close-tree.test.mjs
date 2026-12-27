// Zavření rodokmenu (Soubor › Zavřít, Ctrl+W, Alt+X) vrátí úvodní obrazovku a volba
// „Po spuštění otevřít poslední rodokmen“ je i v Nastavení. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, Key, useApp, menu, settingsField } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-close-"));
const legacy = path.join(dir, "zavirany.rodx");
const saved = path.join(dir, "Zavíraný.atavia");

writeFileSync(
  legacy,
  `<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><Version><MajorVersion>1</MajorVersion><MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>
<General><Name>Zavíraný rodokmen</Name><ActivePerson>1</ActivePerson></General><Photos/><Documents/><Files/><Groups/>
<People>
<Person><Number>1</Number><ID>1</ID><FirstName>Karel</FirstName><LastName>Zavřený</LastName><Gender>M</Gender><Locked>false</Locked><IsLiving>false</IsLiving><Head>false</Head><InsertDate/><LastChange/></Person>
</People><Partnerships/><Trees/></Ancestry>`,
);

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');";

// úklid před ukončením programu (zapsáno před useApp)
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
});

useApp();

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

/** Úvodní obrazovka (bez otevřeného rodokmenu). */
const start = () => el(byText("Otevřít rodokmen…", "button"));

/** Otevře uložený rodokmen ze seznamu naposledy otevřených. */
async function openFromRecent() {
  await click(containing("Zavíraný rodokmen", "button"));
  await el(containing("Karel Zavřený", "h1"));
}

test("Zavřít vrátí úvodní obrazovku a volba je i v Nastavení", async () => {
  // rodokmen uložený v souboru: zavření se na nic neptá
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Zavíraný rodokmen' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    legacy,
  );
  await driver.navigate().refresh();
  await el(containing("Karel Zavřený", "h1"));
  assert.equal(await invoke("save_tree_as", { path: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Zavíraný rodokmen' }]));",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("Karel Zavřený", "h1"));

  await menu("Soubor", "Zavřít");
  await start();
  await gone(containing("Karel Zavřený", "h1"));
  const auto = await el(By.xpath("//label[contains(., 'Po spuštění otevřít poslední rodokmen')]/input"));
  assert.ok(await auto.isSelected());

  // vypnutí v Nastavení se projeví i na úvodní obrazovce
  await click(By.css("header button[title='Nastavení']"));
  const option = await settingsField("other-open-last");
  assert.ok(await option.isSelected());
  await option.click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  assert.equal(await driver.executeScript("return localStorage.getItem('openLastOnStart')"), "false");
  assert.ok(!(await auto.isSelected()));

  // a zaškrtnutí na úvodní obrazovce zase v Nastavení
  await auto.click();
  await click(By.css("header button[title='Nastavení']"));
  assert.ok(await (await settingsField("other-open-last")).isSelected());
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("rodokmen zavřou i klávesy Ctrl+W a Alt+X", async () => {
  await openFromRecent();
  await driver.actions().keyDown(Key.CONTROL).sendKeys("w").keyUp(Key.CONTROL).perform();
  await start();

  await openFromRecent();
  await driver.actions().keyDown(Key.ALT).sendKeys("x").keyUp(Key.ALT).perform();
  await start();
});
