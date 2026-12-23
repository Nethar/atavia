// Výběr osoby, Skupiny a Správa míst ve velkém rodokmenu: seznam jde projít až na konec,
// kreslí se jen viditelné řádky a funguje klávesnice i hledání. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, inModal, Key, modal, useApp } from "./helpers.mjs";
import { closeModal, openTool } from "./search-data.mjs";

const COUNT = 900;
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-picker-"));
const ged = path.join(dir, "velky.ged");
const saved = path.join(dir, "Velky.atavia");

const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (let i = 1; i <= COUNT; i++) {
  const n = String(i).padStart(3, "0");
  lines.push(`0 @I${i}@ INDI`, `1 NAME Osoba${n} /Zkušební/`, "1 SEX M", "1 BIRT", `2 DATE ${1000 + i}`, `2 PLAC Obec${n}`);
}
lines.push("0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

after(async () => {
  await driver?.executeScript("localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');").catch(() => {});
  await (driver ? invoke("close_tree", {}) : null)?.catch(() => {});
  await new Promise((r) => setTimeout(r, 2500));
  try {
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  } catch {
    // dočasnou složku smaže systém
  }
});

useApp();

/** Seznam v okně: počet vykreslených řádků a text posledního řádku, který je opravdu vidět. */
const state = (css) =>
  driver.executeScript(
    `const ul = document.querySelector(arguments[0]); const box = ul.getBoundingClientRect();
     const all = [...ul.querySelectorAll('li:not([aria-hidden])')];
     const seen = all.filter((li) => { const r = li.getBoundingClientRect(); return r.bottom <= box.bottom + 2 && r.top >= box.top - 2; });
     return { rendered: all.length, first: seen[0]?.textContent ?? '', last: seen[seen.length - 1]?.textContent ?? '', top: ul.scrollTop };`,
    css,
  );

async function scrollsToEnd(css, last) {
  assert.ok((await state(css)).rendered < 200, "kreslí se jen viditelná část");
  await driver.wait(
    async () => {
      await driver.executeScript("const ul = document.querySelector(arguments[0]); ul.scrollTop = ul.scrollHeight;", css);
      return (await state(css)).last.includes(last);
    },
    5000,
    `seznam ${css} nedošel na konec (${last})`,
  );
  assert.ok((await state(css)).rendered < 200, "ani na konci se nekreslí všechno");
}

const PICKER = "[aria-modal] input[type=search] + ul";
const active = () => driver.executeScript("return document.querySelector(arguments[0] + ' button.active')?.dataset.name ?? null", PICKER);
const until = (name) => driver.wait(async () => (await active()) === name, 5000, `není vybraná osoba ${name}`);
const press = (key) => driver.actions().sendKeys(key).perform();

test("výběr osoby nabídne všechny osoby", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Velky' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing(`${COUNT} z ${COUNT} osob`), 20000);
  await click(By.css("ul.people button[data-id]"));
  await click(byText("+ Přidat otce", "button"));
  await modal();
  await (await inModal(byText("Osoba z rodokmenu", "button"))).click();
  await el(By.css(PICKER));
  await scrollsToEnd(PICKER, `Osoba${COUNT}`);
});

test("výběr osoby: hledání a klávesnice", async () => {
  const search = await inModal(By.css("input[type=search]"));
  // hledání vrátí seznam nahoru; pořadí slov nerozhoduje
  await search.sendKeys("zkusebni osoba85");
  await driver.wait(async () => (await state(PICKER)).rendered === 10, 5000, "hledání nezúžilo seznam na 10 osob");
  assert.ok((await state(PICKER)).first.includes("Osoba850"));
  await search.clear();
  await search.sendKeys(" ");
  await driver.wait(async () => (await state(PICKER)).rendered > 10, 5000);
  assert.equal((await state(PICKER)).top, 0);

  // šipka dolů přejde z hledání do seznamu, End na konec, Home na začátek
  await search.sendKeys(Key.ARROW_DOWN);
  await press(Key.END);
  await until(`Zkušební Osoba${COUNT}`);
  await driver.wait(async () => (await state(PICKER)).last.includes(`Osoba${COUNT}`), 5000, "poslední osoba není vidět");
  await driver.wait(
    () => driver.executeScript("return document.activeElement?.classList.contains('active') ?? false"),
    5000,
    "vybraná osoba nemá fokus",
  );
  await press(Key.ARROW_UP);
  await until(`Zkušební Osoba${COUNT - 1}`);
  await press(Key.HOME);
  await driver.wait(async () => (await state(PICKER)).top === 0, 5000, "Home nevrátí seznam na začátek");
  await press(Key.ESCAPE);
});

test("Skupiny a Správa míst mají celý seznam", async () => {
  await openTool("Skupiny…");
  await (await inModal(By.css('input[aria-label="Název nové skupiny"]'))).sendKeys("Zkouška");
  await (await inModal(byText("Vytvořit", "button"))).click();
  await el(By.css("[aria-modal] ul.people li input"));
  await scrollsToEnd("[aria-modal] ul.people", `Osoba${COUNT}`);
  await closeModal();

  await openTool("Správa míst…");
  await el(By.css('[aria-modal] ul[role="listbox"] li button'));
  await scrollsToEnd('[aria-modal] ul[role="listbox"]', `Obec${COUNT}`);
  await closeModal();
});
