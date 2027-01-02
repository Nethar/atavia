// Společné pomůcky pro testy ovládání skutečné aplikace přes tauri-driver (WebDriver).
// Každý soubor e2e/*.test.mjs spustí aplikaci znovu (useApp) a začíná s prázdným oknem,
// takže testy jednotlivých funkcí jsou nezávislé a nepotkávají se v jednom souboru.
import { spawn, spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { before, after } from "node:test";
import assert from "node:assert/strict";
import { Builder, By, Capabilities, Key, until, WebElement } from "selenium-webdriver";

const root = path.resolve(import.meta.dirname, "../..");
// Adresář sestavení může nastavení Cargo umístit jinam než do target/ v repozitáři.
const metadata = spawnSync("cargo", ["metadata", "--format-version", "1", "--no-deps", "--offline"], { cwd: root, encoding: "utf8" });
const targetDir = metadata.status === 0 ? JSON.parse(metadata.stdout).target_directory : path.join(root, "target");
export const exe = path.join(targetDir, "debug", process.platform === "win32" ? "atavia.exe" : "atavia");
const driverBin = path.join(os.homedir(), ".cargo", "bin", process.platform === "win32" ? "tauri-driver.exe" : "tauri-driver");

let driverProc;
/** Ovladač okna aplikace (platný po spuštění useApp). */
export let driver;

export const byText = (text, tag = "*") => By.xpath(`//${tag}[normalize-space(.)=${JSON.stringify(text)}]`);
export const containing = (text, tag = "*") => By.xpath(`//${tag}[contains(normalize-space(.), ${JSON.stringify(text)})]`);

/** Prvek se během hledání překreslil. WebKitWebDriver to místo „stale element“ občas ohlásí
    jako „Could not parse element info“; hledání nic nemění, takže se smí zopakovat. */
const redrawn = (e) => e.name === "StaleElementReferenceError" || /Could not parse element info/.test(e.message);

/** Pro ladění v CI: co okno právě ukazuje. */
async function report(what) {
  const shown = await driver
    .executeScript(
      "const w = [...document.querySelectorAll('[aria-modal]')].at(-1);" +
        "return `${location.href} ${innerWidth}x${innerHeight} | ` + (w ? '[okno] ' + w.innerText.slice(0, 600) + ' | ' : '') + document.body.innerText.slice(0, 600)" +
        // hláška o chybě: celý popis i se stopou
        "+ [...document.querySelectorAll('[data-problem] textarea')].map((t) => ' | [chyba] ' + t.value).join('')",
    )
    .catch((e) => `(obsah okna nejde přečíst: ${e.message})`);
  console.log(what, "| okno:", String(shown).replace(/\s+/g, " "));
}

/** Klik míří na místo, kde prvek byl při dotazu. Když se okno zrovna přerovnává (přibyla hláška,
    dočetla se data), trefil by vedlejší prvek nebo nic, a na pomalém Windows se to stává.
    Před každým kliknutím se proto počká, až prvek dva snímky po sobě stojí, nejvýš sekundu. */
const nativeClick = WebElement.prototype.click;
WebElement.prototype.click = async function () {
  await this.getDriver().executeAsyncScript(
    `const [e, done] = arguments, end = Date.now() + 1000;
     // prvek zajetý pod proužkem se jménem nad odrolovanou kartou se napřed odroluje, jako by to udělal člověk
     const strip = document.querySelector("[data-card-name]")?.getBoundingClientRect(), at = e.getBoundingClientRect();
     if (strip && e.closest(".card-host") && at.y + at.height / 2 < strip.bottom + 4) e.scrollIntoView({ block: "center" });
     // skryté okno snímky nekreslí, pak rozhodne časovač
     const frame = (f) => { let ran = false; const once = () => ran || ((ran = true), f()); requestAnimationFrame(once); setTimeout(once, 100); };
     const place = () => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].join(); };
     const check = (before, same) => frame(() => {
       const now = place();
       if (now !== before) same = 0; else same++;
       if (same >= 2 || Date.now() > end) done(); else check(now, same);
     });
     check(place(), 0);`,
    this,
  );
  try {
    return await nativeClick.call(this);
  } catch (e) {
    // do výpisu, co prvek překrylo
    if (e.name === "ElementClickInterceptedError") await report(`překryto: ${e.message.split("\n")[0]}`);
    throw e;
  }
};

export async function el(locator, timeout = 10000) {
  try {
    // Prvek se mezi nalezením a kontrolou viditelnosti může překreslit; pak se najde znovu.
    for (let attempt = 0; ; attempt++) {
      try {
        const e = await driver.wait(until.elementLocated(locator), timeout);
        await driver.wait(until.elementIsVisible(e), timeout);
        return e;
      } catch (err) {
        if (!redrawn(err) || attempt >= 3) throw err;
      }
    }
  } catch (err) {
    if (err.name === "TimeoutError") await report(`nenalezeno: ${locator}`);
    throw err;
  }
}
export async function click(locator) {
  // Okno se mezi nalezením a kliknutím může překreslit (načtení dat, na Windows
  // pomaleji); pak se prvek najde znovu.
  for (let attempt = 0; ; attempt++) {
    try {
      await (await el(locator)).click();
      return;
    } catch (e) {
      if (e.name !== "StaleElementReferenceError" || attempt >= 3) throw e;
    }
  }
}
export async function type(locator, text) {
  const e = await el(locator);
  await e.clear();
  await e.sendKeys(text);
}
/** Otevřené okno, jinak přehled v levém sloupci (hledání, kontrola …). */
export async function modal() {
  const first = await el(By.css("[aria-modal], [data-panel]"));
  const windows = await driver.findElements(By.css("[aria-modal]"));
  return windows.length ? windows[windows.length - 1] : first;
}
/** Prvek v okně, až se objeví: obsah okna se často načítá až po jeho otevření (na Windows pomaleji). */
export async function inModal(locator, timeout = 5000) {
  const until = Date.now() + timeout;
  for (;;) {
    try {
      const m = await modal();
      // XPath „//…“ hledá v celém dokumentu (i v horní liště, kde je třeba tlačítko Zavřít);
      // nejdřív se proto hledá jen uvnitř okna, a když tam nic není, jako dřív
      if (locator.using === "xpath" && String(locator.value).startsWith("//")) {
        const found = await m.findElements(By.xpath("." + locator.value));
        if (found.length) return found[0];
      }
      return await m.findElement(locator);
    } catch (e) {
      if ((e.name !== "NoSuchElementError" && !redrawn(e)) || Date.now() > until) throw e;
      await driver.sleep(50);
    }
  }
}
/** Tlačítka v patičce okna: text, hlavní (barevné) tlačítko a místo na obrazovce (vodorovně i svisle). */
export const footerButtons = () =>
  driver.executeScript(`
    const windows = document.querySelectorAll('[aria-modal]');
    return Object.fromEntries([...windows[windows.length - 1].querySelectorAll('footer button')].map((b) => {
      const r = b.getBoundingClientRect();
      return [b.textContent.trim(), {
        main: b.classList.contains('primary'), focused: b === document.activeElement,
        place: [r.left, r.top, r.width, r.height].map((v) => Math.round(v * 10) / 10).join(' '),
      }];
    }));`);
/** Klik na prvek grafu (SVG); při překrytí vypíše, co je nad ním, a klikne myší na jeho místo. */
export async function clickSvg(element) {
  try {
    await element.click();
  } catch (e) {
    if (e.name !== "ElementClickInterceptedError") throw e;
    const over = await driver.executeScript(
      "const r = arguments[0].getBoundingClientRect(); const e = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return [innerWidth, innerHeight, Math.round(r.x), Math.round(r.y), e?.tagName, e?.getAttribute('class')].join(' ')",
      element,
    );
    console.log("překryto:", over);
    await driver.actions().move({ origin: element }).click().perform();
  }
}
export async function gone(locator, timeout = 10000) {
  // Během překreslení může WebKit hlásit „stale element“; pak to zkusíme znovu.
  try {
    await driver.wait(async () => {
      try {
        return (await driver.findElements(locator)).length === 0;
      } catch (e) {
        if (redrawn(e)) return false;
        throw e;
      }
    }, timeout);
  } catch (err) {
    if (err.name === "TimeoutError") await report(`nezmizelo: ${locator}`);
    throw err;
  }
}

/** Přijímá tauri-driver spojení na portu 4444? */
function portOpen() {
  return new Promise((resolve) => {
    const socket = net.connect(4444, "127.0.0.1");
    socket.once("connect", () => {
      socket.destroy();
      resolve(true);
    });
    socket.once("error", () => resolve(false));
  });
}

/** Čeká, dokud port tauri-driveru nebude v požadovaném stavu (nejvýš `timeout` ms). */
async function waitPort(open, timeout) {
  for (const end = Date.now() + timeout; Date.now() < end; ) {
    if ((await portOpen()) === open) return;
    await new Promise((r) => setTimeout(r, 100));
  }
}

/** Okno se ustálilo: obsah se přes půl sekundy nezměnil (načtení a výpočty doběhly), nejvýš `timeout` ms. */
export async function settled(timeout = 3000) {
  let previous = null;
  let same = 0;
  for (const end = Date.now() + timeout; Date.now() < end; ) {
    const current = await driver.executeScript(
      "return document.body.innerText.length + ':' + document.getElementsByTagName('*').length",
    );
    same = current === previous ? same + 1 : 0;
    if (same >= 2) return;
    previous = current;
    await new Promise((r) => setTimeout(r, 250));
  }
}

/** Program, který testy spouštějí (jiný než sestavený jen s `prepare` v useApp). */
let application = exe;

/** Běží ještě sestavená aplikace (z předchozího souboru testů)? */
function running() {
  if (process.platform === "win32") {
    const out = spawnSync("tasklist", ["/FI", `IMAGENAME eq ${path.basename(application)}`, "/NH"], { encoding: "utf8" });
    return (out.stdout ?? "").toLowerCase().includes(path.basename(application).toLowerCase());
  }
  return spawnSync("pgrep", ["-f", application]).status === 0;
}

/** Násilně ukončí zbylou instanci aplikace. */
function killApp() {
  if (process.platform === "win32") spawnSync("taskkill", ["/F", "/T", "/IM", path.basename(application)]);
  else spawnSync("pkill", ["-9", "-f", application]);
}

/** Spustí aplikaci před testy souboru a na konci ji zavře. */
/**
 * Spustí aplikaci pro testy souboru. `inlineCard`: údaje osoby se upravují přímo
 * na kartě (výchozí v programu); starší testy upravují osobu tlačítkem Upravit v okně.
 * `prepare`: připraví jiný program než sestavený (přenosná verze) a vrátí cestu k němu.
 */
export function useApp({ inlineCard = false, prepare } = {}) {
before(async () => {
  if (prepare) application = prepare();
  assert.ok(existsSync(exe), `chybí sestavená aplikace ${exe} (npm run e2e:build)`);
  // zbytek předchozího běhu by převzal spuštění (program běží jen v jednom okně)
  if (running()) killApp();
  // Na Windows potřebuje tauri-driver msedgedriver odpovídající verzi WebView2.
  const args = process.env.NATIVE_DRIVER ? ["--native-driver", process.env.NATIVE_DRIVER] : [];
  // Na Linuxu vlastní skupina procesů: na konci se ukončí i aplikace, která by
  // jinak mohla zůstat viset a držet výstup testů otevřený (běh by se nezastavil).
  // ATAVIA_E2E: program nevyskakuje s oknem Tip dne při spuštění.
  driverProc = spawn(process.env.TAURI_DRIVER ?? driverBin, args, {
    stdio: ["ignore", "inherit", "inherit"],
    detached: process.platform !== "win32",
    env: { ...process.env, ATAVIA_E2E: "1" },
  });
  // místo pevného čekání: tauri-driver je připravený, jakmile přijímá spojení
  await waitPort(true, 10000);
  const caps = new Capabilities();
  caps.set("tauri:options", { application });
  caps.setBrowserName("wry");
  // Na Windows se relace občas nevytvoří („DevToolsActivePort file doesn't exist“),
  // typicky když je runner zrovna vytížený. Pak se zbylá instance ukončí a zkusí se to znovu.
  // tauri-driver přijímá spojení dřív, než naběhne nativní WebDriver za ním; první požadavek
  // pak skončí „socket hang up“ (ECONNRESET). Tehdy se jen chvíli počká a zkusí znovu.
  for (let attempt = 1; ; attempt++) {
    try {
      driver = await new Builder().withCapabilities(caps).usingServer("http://127.0.0.1:4444/").build();
      break;
    } catch (e) {
      const notReady = e.code === "ECONNRESET" || /ECONNRESET|socket hang up/.test(e.message);
      if (attempt >= 5 || (!notReady && e.name !== "SessionNotCreatedError")) throw e;
      console.log(`relace se nevytvořila (${e.message}), pokus ${attempt + 1}`);
      if (!notReady) killApp();
      await new Promise((r) => setTimeout(r, notReady ? 500 : 2000));
    }
  }
  // Relace může vzniknout dřív, než okno načte stránku programu (na Windows je pak
  // chvíli about:blank); testy začnou až s načteným hlavním oknem.
  await driver.wait(
    () =>
      driver
        .executeScript(
          "return location.href !== 'about:blank' && document.readyState === 'complete' && !!document.querySelector('button')",
        )
        .catch(() => false),
    60000,
    "okno programu se nenačetlo",
  );
  // Testy počítají s češtinou. Jazyk zvolený v předchozím souboru testů se při ukončení
  // programu nemusí stihnout zapsat zpět (zápis localStorage se při SIGKILL ztratí).
  // Stejně tak velikost písma (test font-size) a kompaktní vzhled: rozložily by okno jinak.
  // Nové rodokmeny se hned ukládají a pamatují v naposledy otevřených; program by pak
  // po spuštění otevřel rodokmen z předchozího souboru testů místo úvodní obrazovky.
  const lang = await driver.executeScript("return localStorage.getItem('language')");
  const fontSize = await driver.executeScript("return localStorage.getItem('atavia.fontsize') || localStorage.getItem('atavia.density')");
  const recent = await driver.executeScript("return localStorage.getItem('recentFiles')");
  // skrytý seznam osob (test list-hide): ostatní testy v seznamu klikají; tenký pruh a vlastní tlačítka (side-bar)
  // a přetažené oddíly nebo jiný počet sloupců karty (card-sections, card-edit);
  // vypnutý mini strom (mini-tree) by chyběl testům, které přes něj chodí na příbuzné;
  // také volba Jména žen (links-and-birth-sort, tree-surnames), mění jména v seznamu,
  // a sbalené rodiny a vysvětlivky v seznamu (list-families)
  const moved = await driver.executeScript(
    "const keys = ['atavia.nameMode', 'listFamilies', 'kinLegend', 'sideBar', 'cardMiniTree', 'cardLayout', 'cardSections1', 'cardSections2', 'cardSections3'].filter((k) => localStorage.getItem(k) !== null);" +
      "if ((localStorage.getItem('layout') ?? '').includes('\"listHidden\":true')) keys.push('layout');" +
      "keys.forEach((k) => localStorage.removeItem(k)); return keys.length > 0;",
  );
  if ((lang && lang !== "cs") || fontSize || recent || moved) {
    const reload = async () => {
      await driver.navigate().refresh();
      await driver.wait(
        () => driver.executeScript("return document.readyState === 'complete' && !!document.querySelector('button')").catch(() => false),
        60000,
      );
    };
    // Program mezitím může otevírat poslední rodokmen; až se otevře, zapíše ho do naposledy
    // otevřených znovu a po načtení okna by se otevřel zas. Proto se okno načte s vypnutým
    // otevíráním, a když se zápis stihl vrátit, smaže se a okno se načte ještě jednou.
    const openLast = await driver.executeScript(
      "const v = localStorage.getItem('openLastOnStart'); localStorage.setItem('openLastOnStart', 'false');" +
        "localStorage.setItem('language', 'cs'); localStorage.removeItem('atavia.fontsize'); localStorage.removeItem('atavia.density'); localStorage.removeItem('recentFiles'); return v;",
    );
    await reload();
    await driver.executeScript(
      "localStorage.removeItem('recentFiles'); if (arguments[0] === null) localStorage.removeItem('openLastOnStart'); else localStorage.setItem('openLastOnStart', arguments[0]);",
      openLast,
    );
    await reload();
  }
  // Připomenutí výročí by se nad smyšlenými osobami otevřelo podle dnešního data (na konci
  // prosince kvůli narozeninám 1. ledna) a zakrylo seznam; test calendar si ho zapíná sám.
  await driver.executeScript(
    `localStorage.setItem("calendarSettings", JSON.stringify({ remind: false }));
     localStorage.setItem("cardEditInline", arguments[0] ? "1" : "0");
     window.dispatchEvent(new StorageEvent("storage", { key: "cardEditInline" }));`,
    inlineCard,
  );
}, { timeout: 300000 });

after(async () => {
  await driver?.quit().catch(() => {});
  if (driverProc && process.platform !== "win32") {
    try {
      process.kill(-driverProc.pid, "SIGKILL");
    } catch {
      // skupina už neexistuje
    }
  } else driverProc?.kill();
  // tauri-driver potřebuje chvíli na uvolnění portu pro další soubor
  await waitPort(false, 3000);
  // Program běží jen v jednom okně: kdyby předchozí instance ještě doběhla,
  // další spuštění by se jen předalo jí a test by čekal na okno. Počká se na její konec.
  // Na Windows jinak WebView2 nové instance hned skončí („target frame detached“).
  for (let i = 0; i < 50 && running(); i++) await new Promise((r) => setTimeout(r, 200));
  if (running()) {
    killApp();
    for (let i = 0; i < 25 && running(); i++) await new Promise((r) => setTimeout(r, 200));
  }
});
}

/**
 * Vybere položku z horní lišty: menu("Tisk a export", "GEDCOM…").
 * První text je nabídka v liště, další položky (podnabídky) v ní.
 */
export async function menu(top, ...items) {
  await click(
    By.xpath(`//*[@role='menubar']//button[contains(@class,'top')][normalize-space(text()[1])=${JSON.stringify(top)}]`),
  );
  for (const label of items) {
    // Po znovunačtení okna se rodokmen teprve otevírá a položky na chvíli zašednou. Klik na zašedlou
    // nic neudělá a nabídka zůstane otevřená, proto se čeká na aktivní a po takovém kliku se zopakuje.
    const item = By.xpath(
      `//*[@role='menu']/button[@role='menuitem'][not(@disabled)][normalize-space(.//span[contains(@class,'label')])=${JSON.stringify(label)}]`,
    );
    for (let attempt = 0; attempt < 5; attempt++) {
      await click(item);
      const missed = await driver.executeScript(
        "return [...document.querySelectorAll('[role=menu] > button[role=menuitem]:disabled')].some((b) => b.querySelector('.label')?.textContent.trim() === arguments[0])",
        label,
      );
      if (!missed) break;
    }
  }
}

/** Nový rodokmen (Soubor › Nový rodokmen). */
export const newTree = () => menu("Soubor", "Nový rodokmen");

/**
 * Počká, až bude kurzor v políčku Jméno nové osoby. Založení rodokmenu a osoby zapisuje na disk, a ten
 * je na Windows v CI občas o několik sekund pozadu. Když kurzor nepřijde ani tak, vypíše, kde je.
 */
export async function nameFocused() {
  const start = Date.now();
  const focused = () => driver.executeScript("const e = document.activeElement; return [e?.tagName, e?.placeholder, e?.className].join(' | ')");
  try {
    await driver.wait(async () => (await focused()).split(" | ")[1] === "Jméno", 20000, "kurzor není ve jméně");
  } catch (e) {
    await report(`kurzor je jinde: ${await focused()}`);
    throw e;
  }
  if (Date.now() - start > 2000) console.log(`kurzor ve jméně až za ${Date.now() - start} ms`);
}

/** Nový rodokmen s osobou „Jan Testovací“ (pro testy, které potřebují data). */
export async function newTreeWithPerson() {
  await newTree();
  // při úpravách na kartě se první osoba založí rovnou a píše se do karty
  if (await driver.executeScript("return localStorage.getItem('cardEditInline') === '1'")) {
    const card = "//div[contains(@class,'card-editor')]";
    await el(By.xpath(`${card}//input[@placeholder='Jméno']`));
    await nameFocused();
    await driver.switchTo().activeElement().sendKeys("Jan", Key.TAB);
    // Po uložení jména se karta překreslí; příjmení napsané do ještě starého políčka
    // by se (hlavně na pomalejším Windows) ztratilo. Píše se až po uložení jména.
    await el(containing("Jan", "h1"));
    await (await el(By.xpath(`${card}//input[@placeholder='Příjmení']`))).sendKeys("Testovací", Key.TAB);
    // Po uložení příjmení se záhlaví karty (mini strom) může přeskládat a posunout políčka;
    // klik na pohlaví až po ustálení, jinak by na pomalém Windows trefil vedlejší volbu.
    await el(containing("Jan Testovací", "h1"));
    await settled();
    await (await el(By.xpath(`${card}//label[contains(., 'muž')]/input`))).click();
    await el(containing("Jan Testovací", "h1"));
    // Pohlaví se ukládá samo a karta se po uložení překreslí; políčko upravené dřív by
    // se vrátilo na uloženou hodnotu (na Windows), takže se počká na uložení a ustálení.
    await el(By.css("section.person.Male"));
    await settled();
    return;
  }
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Jan");
  await (await inModal(By.css('input[placeholder="Příjmení"]'))).sendKeys("Testovací");
  await (await inModal(By.xpath(".//label[contains(., 'muž')]/input"))).click();
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(containing("Jan Testovací", "h1"));
}

/** Otevře vedle stromu panel „Nastavení stromu“ (orientace, spojnice, boxy …), není-li otevřený. */
export async function treeLook() {
  if (!(await driver.findElements(By.css("aside.tree-settings"))).length) await click(By.css("[data-tree-settings]"));
  await el(By.css("aside.tree-settings"));
}

/** „Upravit rozložení“ zobrazeného stromu z nabídky Moje stromy ▾. */
export async function editLayout() {
  await click(By.css("button.my-trees"));
  await click(By.xpath('//button[@role="menuitem"][contains(., "Upravit rozložení")]'));
}

/** Strom předků z tlačítka „Předci ▾“: všichni, po meči, nebo po přeslici. */
export async function ancestorsTree(kind = "Všichni předci") {
  await click(By.css('button[data-mode="ancestors"]'));
  await click(By.xpath(`//button[@role="menuitem"][contains(., ${JSON.stringify(kind)})]`));
}

/** Akce z nabídky „⋯ Další“ na kartě osoby (Shrnutí (text)…, Formulář (PDF)…, Sloučit s jinou osobou… …). */
export async function cardMore(label) {
  await click(By.css("button.more[aria-haspopup='menu']"));
  await click(By.xpath(`//button[@role="menuitem"][normalize-space(.)=${JSON.stringify(label)}]`));
}

/** Nová žena tlačítkem „+ Osoba ▾“ u seznamu osob. */
export async function addWoman() {
  await click(By.css(".split button.add-sex"));
  await click(By.xpath('//button[@role="menuitem"][normalize-space(.)="Přidat ženu"]'));
}

/** Nový prázdný ručně upravený strom: Strom › Moje stromy ▾ › Nový prázdný strom… */
export async function newEmptyTree(name) {
  await click(By.css("[data-view=tree]"));
  await click(By.css("button.my-trees"));
  await click(By.xpath('//button[@role="menuitem"][normalize-space(.)="Nový prázdný strom…"]'));
  await (await inModal(By.css("input"))).sendKeys(name);
  await (await inModal(byText("Vytvořit", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await el(byText("+ Komentář…", "button"));
}

export { By, Key, until, assert };

/** Přepne Jména žen („birth“ = rodné příjmení, „married“ = po sňatku) odkazem v nabídce nad seznamem osob. */
export async function womenNames(mode) {
  await click(By.css("button.sort-button"));
  await click(By.xpath("//div[contains(@class,'list-menu')]//button[contains(., 'Jména žen')]"));
  await click(By.css(`[aria-modal] [data-name-mode='${mode}']`));
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(By.css("[aria-modal]"));
}

/**
 * Prvek okna Nastavení podle id: přepne na záložku, ve které je, a posune ho
 * do viditelné části.
 */
export async function settingsField(id) {
  const e = await driver.wait(until.elementLocated(By.css(`[aria-modal] #${id}`)), 10000);
  const tab = await driver.executeScript(
    "const p = arguments[0].closest('[role=tabpanel]'); return p ? p.getAttribute('aria-labelledby') : null;",
    e,
  );
  if (tab) {
    await click(By.id(tab));
    await driver.wait(
      async () => await driver.executeScript("return !arguments[0].closest('[role=tabpanel]').hidden", e),
      5000,
    );
  }
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", e);
  return e;
}
