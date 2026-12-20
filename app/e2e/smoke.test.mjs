// Průchod celým programem nad vygenerovaným rodokmenem (syntetický soubor Ancestry 1):
// každá funkce z nabídek horní lišty se otevře a zavře, strom se přepne
// do všech druhů. Po každém kroku nesmí v okně zůstat chyba skriptu ani hláška o chybě.
import { test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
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
  menu,
  Key,
  settled,
  treeLook,
  until,
  useApp,
} from "./helpers.mjs";

useApp();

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
const watchErrors = () =>
  driver.executeScript(`
    if (!window.__errors) {
      window.__errors = [];
      addEventListener("error", (e) => window.__errors.push(String(e.message)));
      addEventListener("unhandledrejection", (e) => window.__errors.push(String(e.reason?.message ?? e.reason)));
    }`);

/** Chyby skriptu a viditelné hlášky o chybě od posledního volání. */
async function problems(step) {
  const found = await driver.executeScript(`
    const errs = window.__errors.splice(0);
    for (const e of document.querySelectorAll(".error, .error-text"))
      if (e.offsetParent && e.textContent.trim()) errs.push("hláška: " + e.textContent.trim().slice(0, 200));
    return errs;`);
  return found.map((e) => `${step}: ${e}`);
}

/** Zavře otevřená okna (Escape, jinak tlačítko Zavřít / Storno). */
async function closeAll() {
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

test(
  "všechny nabídky a stromy nad vygenerovaným rodokmenem bez chyby",
  { timeout: 300000 },
  async () => {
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
    const found = [];
    // lišta se v okně výchozí šířky vejde (zalomí se), nic nepřetéká mimo okno
    const overflow = await driver.executeScript(
      "const h = document.querySelector('header'); return [h.scrollWidth, h.clientWidth, document.documentElement.scrollWidth, innerWidth]",
    );
    assert.ok(overflow[0] <= overflow[1] && overflow[2] <= overflow[3], `lišta přetéká: ${overflow}`);

    // všechny funkce z horní lišty, i z podnabídek (Importovat, Velikost písma)
    const paths = [];
    const featureLabels = () =>
      driver.executeScript(
        "return [...document.querySelectorAll('.drop > [role=menuitem][data-feature]:not(:disabled) .label')].map((s) => s.textContent.trim())",
      );
    for (const top of ["Soubor", "Úpravy", "Rodokmen", "Tisk a export", "Přehledy", "Nápověda"]) {
      await menu(top);
      const subs = await driver.executeScript(
        "return [...document.querySelectorAll('.drop > [role=menuitem][aria-haspopup]:not(:disabled) .label')].map((s) => s.textContent.trim())",
      );
      for (const label of await featureLabels()) paths.push([top, label]);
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
    }
    assert.ok(paths.length > 20, `málo položek v nabídkách: ${paths.length}`);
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

    await click(byText("Strom", "button"));
    for (const kind of ["Předci", "Potomci", "Příbuzenstvo", "Rodina"]) {
      const buttons = await driver.findElements(byText(kind, "button"));
      if (!buttons.length) {
        found.push(`strom: chybí tlačítko ${kind}`);
        continue;
      }
      await buttons[0].click();
      await settled();
      found.push(...(await problems(`strom ${kind}`)));
      // nabídka předků se zavře, orientace je v panelu Vzhled
      await driver.actions().sendKeys(Key.ESCAPE).perform();
      await treeLook();
      for (const dirLabel of ["Na šířku", "Na výšku"]) {
        const b = await driver.findElements(byText(dirLabel, "button"));
        if (b.length) {
          await b[0].click();
          await settled();
          found.push(...(await problems(`strom ${kind} ${dirLabel}`)));
        }
      }
    }
    assert.ok(
      (await driver.findElements(By.css("svg g.node"))).length > 1,
      "strom má osoby",
    );
    // prázdné a desetinné pole počtu generací nesmí skončit chybou
    await (await driver.findElements(byText("Předci", "button")))[0].click();
    await driver.actions().sendKeys(Key.ESCAPE).perform();
    for (const value of ["", "2.5"]) {
      const input = await driver.findElement(
        By.css('input[aria-label="Generace předků"]'),
      );
      await input.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE, value);
      await settled();
      found.push(...(await problems(`generace předků „${value}“`)));
    }

    assert.deepEqual(found, []);
    await driver.executeScript(
      "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles');",
    );
    // na Windows otevřený soubor nejde smazat: rodokmen se zavře a mazání se zkusí znovu
    await driver.executeAsyncScript(
      "const done = arguments[arguments.length - 1]; window.__TAURI_INTERNALS__.invoke('close_tree', {}).then(() => done(), () => done());",
    );
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  },
);
