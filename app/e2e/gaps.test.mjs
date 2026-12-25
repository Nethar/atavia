// Co mi v rodokmenu chybí (nabídka Přehledy, přehled v levém sloupci).
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, click, containing, driver, el, menu, newTreeWithPerson, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-gaps-"));
const ged = path.join(dir, "bratranci.ged");
const saved = path.join(dir, "Bratranci.atavia");

writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Václav /Kmenový/", "1 SEX M", "1 BIRT", "2 DATE 1850", "1 FAMS @F1@",
    "0 @I2@ INDI", "1 NAME Rozálie /Kmenová/", "1 SEX F", "1 BIRT", "2 DATE 1852", "1 FAMS @F1@",
    "0 @I3@ INDI", "1 NAME Josef /Kmenový/", "1 SEX M", "1 FAMC @F1@", "1 FAMS @F2@",
    "0 @I4@ INDI", "1 NAME Marie /Kmenová/", "1 SEX F", "1 FAMC @F1@", "1 FAMS @F3@",
    "0 @I5@ INDI", "1 NAME Anna /Jiná/", "1 SEX F", "1 FAMS @F2@",
    "0 @I6@ INDI", "1 NAME Karel /Cizí/", "1 SEX M", "1 FAMS @F3@",
    "0 @I7@ INDI", "1 NAME Tomáš /Kmenový/", "1 SEX M", "1 SOUR @S1@", "1 BIRT", "2 DATE 1901", "1 DEAT", "2 DATE 1970", "1 FAMC @F2@", "1 FAMS @F4@",
    "0 @I8@ INDI", "1 NAME Ludmila /Cizí/", "1 SEX F", "1 BIRT", "2 DATE 1905", "2 SOUR @S1@", "3 PAGE 12", "1 DEAT", "2 DATE 1980", "1 FAMC @F3@", "1 FAMS @F4@",
    "0 @I9@ INDI", "1 NAME Pavel /Kmenový/", "1 SEX M", "1 FAMC @F4@",
    "0 @F1@ FAM", "1 HUSB @I1@", "1 WIFE @I2@", "1 CHIL @I3@", "1 CHIL @I4@",
    "0 @F2@ FAM", "1 HUSB @I3@", "1 WIFE @I5@", "1 CHIL @I7@",
    "0 @F3@ FAM", "1 HUSB @I6@", "1 WIFE @I4@", "1 CHIL @I8@",
    "0 @F4@ FAM", "1 HUSB @I7@", "1 WIFE @I8@", "1 CHIL @I9@", "1 MARR", "2 DATE 1925",
    "0 @S1@ SOUR", "1 TITL Matrika Telč",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');";
after(async () => {
  await driver?.executeScript(CLEAR).catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

const listItem = (name) => By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.), ${JSON.stringify(name)})]`);

test("co mi chybí pro vybranou osobu", async () => {
  await newTreeWithPerson();
  await menu("Přehledy", "Co mi chybí");
  await el(containing("Předkové osoby Jan Testovací: 0 známých"));
  await el(containing("0 / 2"));
  // osobě bez rodičů chybí oba
  await el(containing("chybí otec i matka"));
  await el(containing("Doplňte datum a místo narození"));
});

test("ztráta předků: rodiče bratranec a sestřenice", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Bratranci' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await click(listItem("Kmenový Pavel"));
  await el(containing("Pavel Kmenový", "h1"));
  await menu("Přehledy", "Co mi chybí");
  // 3. generace: Václav a Rozálie jsou ve vývodu dvakrát
  await el(containing("Ztráta předků: 20 % (2 z 10 známých míst ve vývodu obsadili opakovaní předci)"));
  await el(By.xpath("//td[contains(@class,'rep')][normalize-space(.)='↻ 2']"));
  const select = await el(By.css("[data-panel] select"));
  await select.sendKeys("Opakovaní předci");
  await el(containing("Opakovaní předci (2)", "option"));
  const items = await driver.findElements(By.xpath("//ul[contains(@class,'items')]//button"));
  const texts = await Promise.all(items.map((b) => b.getText()));
  assert.equal(texts.length, 2);
  for (const t of texts) assert.match(t, /2× ve vývodu, poprvé v 3\. generaci/);
  assert.ok(texts.some((t) => t.includes("Václav Kmenový")));
});

test("prameny zvlášť u narození, svatby a úmrtí", async () => {
  const show = async (name) => {
    await driver.executeScript(
      "const s = document.querySelector('[data-panel] select');" +
        "s.selectedIndex = [...s.options].findIndex((o) => o.textContent.trim().startsWith(arguments[0]));" +
        "s.dispatchEvent(new Event('change', { bubbles: true }));",
      name,
    );
    // počet v závorce u položky = počet řádků seznamu
    await driver.wait(
      () =>
        driver.executeScript(
          "const o = document.querySelector('[data-panel] select').selectedOptions[0]?.textContent.trim() ?? '';" +
            "return o.startsWith(arguments[0]) && o.endsWith(`(${document.querySelectorAll('[data-panel] .items li').length})`);",
          name,
        ),
      5000,
    );
    const items = await driver.findElements(By.xpath("//ul[contains(@class,'items')]//button"));
    return Promise.all(items.map((b) => b.getText()));
  };
  const births = await show("Narození bez pramene");
  assert.match(births.find((t) => t.includes("Tomáš Kmenový")), /má obecný pramen/);
  assert.ok(!births.some((t) => t.includes("Ludmila")));
  assert.ok(!births.find((t) => t.includes("Pavel Kmenový")).includes("obecný"));
  const weddings = await show("Svatba bez pramene");
  assert.equal(weddings.filter((t) => /Tomáš.*⚭.*Ludmila/.test(t)).length, 1, weddings.join(" | "));
  const deaths = await show("Úmrtí bez pramene");
  assert.ok(deaths.some((t) => t.includes("Ludmila")));
  const images = await show("Pramen bez obrázku");
  assert.equal(images.length, 2);
  assert.match(images.find((t) => t.includes("Tomáš")), /celá osoba/);
  assert.match(images.find((t) => t.includes("Ludmila")), /narození/i);
});
