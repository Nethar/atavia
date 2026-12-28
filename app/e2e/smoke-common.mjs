// Společné pro průchod celým programem (smoke*.test.mjs) nad vygenerovaným rodokmenem
// (syntetický soubor Ancestry 1). Průchod je rozdělený do několika souborů, aby se dal
// rozložit mezi souběžné části testů v CI (e2e/shard.mjs); každý soubor otevře rodokmen znovu.
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  assert,
  By,
  containing,
  driver,
  el,
  menu,
  Key,
  settled,
  until,
} from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-smoke-"));
const file = path.join(dir, "generovany.rodx");

/** Rodokmen o čtyřech generacích: každý pár má tři děti, děti si berou partnery zvenku. */
function generated() {
  const people = [];
  const partnerships = [];
  let n = 0;
  const person = (given, surname, sex, birth, extra = "") => {
    n++;
    const death =
      birth < 1930
        ? `<Death><Date>${birth + 70}</Date><Place>Praha</Place></Death>`
        : "";
    people.push(
      `<Person><Number>${n}</Number><ID>${n}</ID><FirstName>${given}</FirstName><LastName>${surname}</LastName>` +
        `<Gender>${sex}</Gender><Locked>false</Locked><IsLiving>${birth >= 1930}</IsLiving>` +
        `<Birth><Date>${(n % 28) + 1}.${(n % 12) + 1}.${birth}</Date><Place>Brno</Place></Birth>${death}` +
        `<Head>false</Head>${extra}<InsertDate/><LastChange/></Person>`,
    );
    return n;
  };
  let couples = [
    [person("Jan", "Kořen", "M", 1850), person("Marie", "Kořenová", "F", 1852)],
  ];
  for (const year of [1880, 1910, 1940, 1970]) {
    const next = [];
    for (const [f, m] of couples) {
      partnerships.push(
        `<Partnership><Partner1>${f}</Partner1><Partner2>${m}</Partner2><Tag1>0</Tag1><Tag2>0</Tag2><Type>1</Type>` +
          `<WeddingDate>1.6.${year - 5}</WeddingDate><WeddingPlace>Brno</WeddingPlace></Partnership>`,
      );
      for (let k = 0; k < 3 && n < 120; k++) {
        const parents = `<Father>${f}</Father><Mother>${m}</Mother>`;
        if (k % 2 === 0) {
          const child = person(`Syn${n}`, "Kořen", "M", year + k, parents);
          next.push([child, person(`Žena${n}`, "Cizí", "F", year + k)]);
        } else person(`Dcera${n}`, "Kořenová", "F", year + k, parents);
      }
    }
    couples = next;
  }
  return `<?xml version="1.0" encoding="UTF-8"?>
<Ancestry><Version><MajorVersion>1</MajorVersion><MinorVersion>0</MinorVersion><Release>21</Release><Build>86</Build></Version>
<General><Name>Generovaný</Name><ActivePerson>1</ActivePerson></General><Photos/><Documents/><Files/><Groups/>
<People>${people.join("\n")}</People><Partnerships>${partnerships.join("\n")}</Partnerships><Trees/></Ancestry>`;
}
writeFileSync(file, generated());

/** Zachytávání chyb skriptu v okně (po každém načtení stránky znovu). */
export const watchErrors = () =>
  driver.executeScript(`
    if (!window.__errors) {
      window.__errors = [];
      addEventListener("error", (e) => window.__errors.push(String(e.message)));
      addEventListener("unhandledrejection", (e) => window.__errors.push(String(e.reason?.message ?? e.reason)));
      // opakovaná položka seznamu okno nezastaví, ale do dat pro okno nepatří
      const log = console.error;
      console.error = (...all) => { if (/^dvakrát stejná/.test(all[0])) window.__errors.push(all[0]); log(...all); };
    }`);

/** Chyby skriptu a viditelné hlášky o chybě od posledního volání. */
export async function problems(step) {
  const found = await driver.executeScript(`
    const errs = window.__errors.splice(0);
    for (const e of document.querySelectorAll(".error, .error-text"))
      if (e.offsetParent && e.textContent.trim()) errs.push("hláška: " + e.textContent.trim().slice(0, 200));
    // hláška o části okna, která se nevykreslila (features/diagnostics); z nabídky otevřená chyba není
    for (const p of document.querySelectorAll("[data-problem]")) {
      if (p.dataset.problem !== "manual") errs.push(p.querySelector("textarea").value.slice(0, 1200));
      [...p.querySelectorAll(".buttons button")].find((b) => b.textContent === "Zavřít")?.click();
    }
    return errs;`);
  return found.map((e) => `${step}: ${e}`);
}

/** Zavře otevřená okna (Escape, jinak tlačítko Zavřít / Storno). */
export async function closeAll() {
  for (let i = 0; i < 5; i++) {
    if (
      (await driver.findElements(By.css("[aria-modal], [role=menu]")))
        .length === 0
    )
      return;
    // otevřená nabídka se zavře klikem mimo ni (Escape z WebDriveru na Windows okno nedostane)
    await driver.executeScript(
      "(document.querySelector('[role=menubar] ~ .backdrop') ?? document.querySelector('[role=menu]')?.previousElementSibling)?.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))",
    );
    await new Promise((r) => setTimeout(r, 200));
    if (
      (await driver.findElements(By.css("[aria-modal], [role=menu]")))
        .length === 0
    )
      return;
    await driver.actions().sendKeys(Key.ESCAPE).perform();
    await new Promise((r) => setTimeout(r, 300));
    if (
      (await driver.findElements(By.css("[aria-modal], [role=menu]")))
        .length === 0
    )
      return;
    const close = await driver.findElements(
      By.xpath(
        "//*[@aria-modal]//button[normalize-space(.)='Zavřít' or normalize-space(.)='Storno' or normalize-space(.)='Zrušit' or normalize-space(.)='×' or @aria-label='Zavřít']",
      ),
    );
    if (close.length)
      await driver.executeScript(
        "arguments[0].click()",
        close[close.length - 1],
      );
    await new Promise((r) => setTimeout(r, 300));
  }
}

/** Otevře vygenerovaný rodokmen (jako naposledy otevřený při spuštění) a začne hlídat chyby. */
export async function openGenerated() {
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Generovaný' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    file,
  );
  await driver.navigate().refresh();
  await el(containing("Jan Kořen", "h1"), 20000);
  await watchErrors();
  // po otevření se může samo ukázat okno (např. připomenutí výročí)
  await new Promise((r) => setTimeout(r, 1500));
  await closeAll();
}

/** Otevře a zavře každou funkci z daných nabídek horní lišty, i z podnabídek; vrátí nalezené chyby. */
export async function walkMenus(tops) {
  // Nápověda na webu se jen zapíše (viz openHelp). Skutečný prohlížeč by se otevřel až
  // po chvíli, převzal zaměření a zavřel by právě otevřenou nabídku.
  await driver.executeScript("window.__helpOpened = []");
  const found = [];
  const paths = [];
  const featureLabels = () =>
    driver.executeScript(
      "return [...document.querySelectorAll('.drop > [role=menuitem][data-feature]:not(:disabled) .label')].map((s) => s.textContent.trim())",
    );
  for (const top of tops) {
    await menu(top);
    const subs = await driver.executeScript(
      "return [...document.querySelectorAll('.drop > [role=menuitem][aria-haspopup]:not(:disabled) .label')].map((s) => s.textContent.trim())",
    );
    const own = await featureLabels();
    for (const label of own) paths.push([top, label]);
    await closeAll();
    for (const s of subs) {
      if (s === "Naposledy otevřené") continue;
      await menu(top, s);
      const inner = await driver.executeScript(
        "return [...document.querySelectorAll('.sub > [role=menuitem][data-feature]:not(:disabled) .label')].map((s) => s.textContent.trim())",
      );
      for (const label of inner) paths.push([top, s, label]);
      await closeAll();
    }
    assert.ok(paths.some((p) => p[0] === top), `nabídka ${top} nemá žádnou funkci`);
  }
  for (const path of paths) {
    await menu(...path);
    // okno funkce se otevře a načte (výpočty nad celým rodokmenem)
    await driver.wait(until.elementLocated(By.css("[aria-modal]")), 1500).catch(() => {});
    await settled();
    const where = path.join(" › ");
    found.push(...(await problems(where)));
    await closeAll();
    found.push(...(await problems(`${where} (zavření)`)));
  }
  if (tops.includes("Nápověda")) {
    const opened = await driver.executeScript("return window.__helpOpened");
    assert.ok(opened.some((url) => url.startsWith("https://atavia.nethar.cz/")), `nápověda na webu se neotevřela: ${opened}`);
  }
  return found;
}

/** Zavře rodokmen a smaže dočasný soubor. */
export async function finish() {
  await driver.executeScript(
    "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');",
  );
  // na Windows otevřený soubor nejde smazat: rodokmen se zavře a mazání se zkusí znovu
  await driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('close_tree', {}).then(() => done(), () => done());",
  );
  rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
}
