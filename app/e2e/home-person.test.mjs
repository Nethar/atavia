// Domovská osoba: nastaví se pravým tlačítkem u osoby, tlačítko 🏠 v horní liště na ni
// vrátí. Rodokmen se otevře na naposledy prohlížené osobě, s volbou v Nastavení na domovské. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, inModal, settingsField, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-home-"));
const ged = path.join(dir, "domov.ged");
const saved = path.join(dir, "Domov.atavia");

writeFileSync(
  ged,
  [
    "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
    "0 @I1@ INDI", "1 NAME Adam /Domácí/", "1 SEX M",
    "0 @I2@ INDI", "1 NAME Eva /Domácí/", "1 SEX F",
    "0 @I3@ INDI", "1 NAME Cyril /Domácí/", "1 SEX M",
    "0 TRLR",
  ].join("\n") + "\n",
);

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles'); localStorage.removeItem('otherSettings');";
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
const homeButton = By.css("header button.home");

async function personMenu(name, item) {
  await driver.actions().contextClick(await el(listItem(name))).perform();
  await click(By.xpath(`//div[@role='menu']/button[normalize-space(.)=${JSON.stringify(item)}]`));
}

async function reopen() {
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Domov' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(listItem("Domácí Adam"), 20000);
}

test("domovská osoba: nastavení, tlačítko 🏠 a osoba po otevření rodokmenu", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await reopen();

  // bez domovské osoby tlačítko jen poradí, jak ji nastavit
  assert.match(await (await el(homeButton)).getAttribute("class"), /unset/);
  await click(homeButton);
  await el(containing("pravým tlačítkem", "div"));

  await personMenu("Domácí Eva", "Nastavit jako domovskou osobu");
  await el(containing("Domovská osoba: Domácí Eva"));
  await click(listItem("Domácí Cyril"));
  await el(containing("Cyril Domácí", "h1"));
  assert.equal(await (await el(homeButton)).getAttribute("title"), "Domovská osoba: Domácí Eva");
  await click(homeButton);
  await el(containing("Eva Domácí", "h1"));

  // příště se rodokmen otevře na naposledy prohlížené osobě, i když je domovská jiná
  await click(listItem("Domácí Cyril"));
  await el(containing("Cyril Domácí", "h1"));
  await reopen();
  await el(containing("Cyril Domácí", "h1"));

  // s volbou v Nastavení se otevře na domovské
  await click(By.css("header button[title='Nastavení']"));
  const option = await settingsField("other-open-on-home");
  assert.equal(await option.isSelected(), false);
  await option.click();
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await reopen();
  await el(containing("Eva Domácí", "h1"));

  // bez domovské osoby se i se zapnutou volbou otevře na naposledy prohlížené
  await personMenu("Domácí Eva", "Zrušit domovskou osobu");
  await click(listItem("Domácí Cyril"));
  await el(containing("Cyril Domácí", "h1"));
  await reopen();
  await el(containing("Cyril Domácí", "h1"));
  assert.match(await (await el(homeButton)).getAttribute("class"), /unset/);
  assert.equal(await invoke("close_tree", {}), null);
});
