// Seznam osob a karta podle připomínek testerů: skupiny příjmení bez ohledu na velikost
// písmen, volba Nadpisy příjmení, „pozd.“ u mužů, vybraná osoba není schovaná pod nadpisem
// skupiny, jméno nahoře na odrolované kartě a kompaktní vzhled. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, Key, inModal, settled, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-list-"));
const ged = path.join(dir, "seznam.ged");
const saved = path.join(dir, "Seznam.atavia");

// Jan Kluiber a Petr KLUIBER (jedna skupina), Karel Dvořák rozený Novák,
// a hodně Dvořáků, aby se seznam posouval
const lines = [
  "0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8",
  "0 @I1@ INDI", "1 NAME Jan /Kluiber/", "1 SEX M",
  "0 @I2@ INDI", "1 NAME Petr /KLUIBER/", "1 SEX M",
  "0 @I3@ INDI", "1 NAME Karel /Dvořák/", "1 SEX M", "1 NAME Karel /Novák/", "2 TYPE birth",
  "0 @I4@ INDI", "1 NAME Marie /Dvořáková/", "1 SEX F",
];
for (let i = 10; i < 70; i++) {
  lines.push(`0 @I${i}@ INDI`, `1 NAME Osoba${i} /Adámek/`, "1 SEX F", "1 BIRT", `2 DATE ${1800 + i}`);
  for (let k = 0; k < 4; k++) lines.push("1 RESI", `2 DATE ${1820 + i + k}`, `2 PLAC Obec${k}`);
}
// Osoba10 (nahoře ve skupině) je matkou Osoby68 (dole)
lines.push("0 @F1@ FAM", "1 WIFE @I10@", "1 CHIL @I68@");
lines.push("0 TRLR");
writeFileSync(ged, lines.join("\n") + "\n");

const CLEAR = "localStorage.removeItem('openLastOnStart'); localStorage.removeItem('recentFiles'); localStorage.removeItem('atavia.nameMode'); localStorage.removeItem('atavia.density');";
const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );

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

useApp({ inlineCard: true });

const groups = () => driver.executeScript("return [...document.querySelectorAll('ul.people li.group span:first-child')].map((s) => s.textContent.trim())");
async function sortMenu(selector) {
  await click(By.css("button.sort-button"));
  await click(By.css(selector));
  await click(By.css("button.sort-button"));
}

test("seznam: skupiny bez ohledu na velikost písmen, nadpisy, pozd. u mužů", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Seznam' }]));" +
      "localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  await el(containing("64 z 64 osob"), 20000);

  // Kluiber a KLUIBER jsou jedna skupina
  const g = await groups();
  assert.equal(g.filter((x) => x.toLowerCase() === "kluiber").length, 1, JSON.stringify(g));

  // nadpisy jdou vypnout (a zapnout)
  await sortMenu("input[data-headings]");
  await driver.wait(async () => (await groups()).length === 0, 5000);
  await sortMenu("input[data-headings]");
  await driver.wait(async () => (await groups()).length > 0, 5000);

  // rodné příjmení: u muže „pozd.“, ne „provd.“
  await click(By.css("button.sort-button"));
  await click(By.xpath("//label[contains(., 'Rodné příjmení')]/input"));
  await click(By.css("button.sort-button"));
  const karel = await el(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Karel')]"));
  await driver.wait(async () => /pozd\. Dvořák/.test(await karel.getText()), 5000);
  assert.doesNotMatch(await karel.getText(), /provd\./);
  await click(By.css("button.sort-button"));
  await click(By.xpath("//label[contains(., 'Příjmení po sňatku')]/input"));
  await click(By.css("button.sort-button"));

  // muž dostane v nabídce jen příjmení mužů, žena jen příjmení žen
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Karel')]"));
  const offered = () =>
    driver.executeScript(
      "const i = document.querySelector('.card-editor input.surname'); return [...document.getElementById(i.getAttribute('list')).options].map((o) => o.value)",
    );
  // počká na kartu Karla (předtím byla vybraná žena s jiným seznamem)
  await el(containing("Karel Dvořák", "h1"));
  await driver.wait(
    () => driver.executeScript("return document.querySelector('.card-editor input.surname')?.getAttribute('list') === 'sg-surname-male'"),
    5000,
  );
  assert.ok((await offered()).includes("Dvořák"));
  assert.ok(!(await offered()).includes("Dvořáková"));
  // Marie může být v seznamu mimo viditelnou část
  const marie = await el(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Marie')]"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' }); arguments[0].click()", marie);
  await el(containing("Marie Dvořáková", "h1"));
  await driver.wait(async () => (await offered()).includes("Dvořáková"), 5000);
  assert.ok(!(await offered()).includes("Dvořák"));

  // rada k příjmení je pod ⓘ u jména, při psaní se nic neukazuje
  await (await el(By.css(".card-editor input.surname"))).click();
  assert.equal((await driver.findElements(By.css("[data-info-tip]"))).length, 0);
  // rada se ukáže najetím myší na ⓘ a zmizí, když myš odjede
  await driver.actions().move({ origin: await el(By.css("[data-surname-info]")) }).perform();
  await el(By.css("[data-info-tip]"));
  await driver.actions().move({ origin: await el(By.css(".card-editor input.surname")) }).perform();
  await driver.wait(async () => (await driver.findElements(By.css("[data-info-tip]"))).length === 0, 3000);
});

test("vybraná osoba není schovaná pod nadpisem skupiny", async () => {
  await driver.manage().window().setRect({ width: 1100, height: 560 });
  // osoba dole v seznamu, pak klik na matku na kartě: seznam vyjede nahoru ke skupině Adámek
  // osoba je pod viditelnou částí: posune se k ní napřed, až se zmenšené okno ustálí
  await settled();
  const low = By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Osoba68')]");
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", await el(low));
  await click(low);
  await el(containing("Osoba68", "h1"));
  // cesta k výchozí osobě se dopočítá až po kartě a na úzkém okně rodiče posune; klik by minul
  await settled();
  // tlačítko je v nízkém okně zpola schované: stisk by kartu posunul a uvolnění dopadlo jinam
  const mother = By.xpath("//section[contains(@class,'parents')]//button[contains(@class,'chip')][contains(., 'Osoba10')]");
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' })", await el(mother));
  await settled();
  await click(mother);
  await el(containing("Osoba10", "h1"));
  // seznam se posune až s dalším vykresleným snímkem, na vytíženém počítači i po více než půl vteřině
  let last;
  const uncovered = async () => {
    last = await driver.executeScript(`
      const l = document.querySelector('ul.people'), top = l.getBoundingClientRect().top;
      const b = document.querySelector('ul.people button.active').getBoundingClientRect();
      let cover = top;
      for (const g of l.querySelectorAll('li.group')) { const x = g.getBoundingClientRect(); if (x.top <= top + 1 && x.bottom > cover) cover = x.bottom; }
      return { button: b.top, cover, bottom: l.getBoundingClientRect().bottom, scroll: l.scrollTop };`);
    return last.button >= last.cover - 1 && last.button < last.bottom;
  };
  await driver.wait(uncovered, 10000).catch(() => assert.fail(JSON.stringify(last)));
  await settled();
  assert.ok(await uncovered(), JSON.stringify(last));
});

test("karta: jméno na proužku po odrolování", async () => {
  await driver.manage().window().setRect({ width: 1000, height: 520 });
  await click(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Osoba12')]"));
  await el(containing("Osoba12", "h1"));
  const NAME = By.css("[data-card-name]");
  const box = () =>
    driver.executeScript(`
      const r = (q) => { const x = document.querySelector(q).getBoundingClientRect(); return [x.left, x.top, x.width, x.height]; };
      return JSON.stringify([r('.detail'), [document.querySelector('.detail').scrollHeight, document.querySelector('.card-host').offsetTop]]);`);
  assert.equal((await driver.findElements(NAME)).length, 0);
  const before = await box();
  // stačí, že odjede nadpis: spodek záhlaví (tlačítka, cesta) je pořád vidět
  await driver.executeScript(`
    const d = document.querySelector('.detail');
    d.scrollTop += document.querySelector('h1').getBoundingClientRect().bottom - d.getBoundingClientRect().top + 2;`);
  const name = await el(NAME);
  assert.match(await name.getAttribute("textContent"), /Osoba12[\s\S]*1812/);
  const left = await driver.executeScript("return document.querySelector('section.person').getBoundingClientRect().bottom - document.querySelector('.detail').getBoundingClientRect().top");
  assert.ok(left > 0, `záhlaví už není vidět (${left})`);
  // plocha karty ani její obsah se nepohnou
  assert.equal(await box(), before);

  // dlouhé jméno se zkrátí a nic nevytlačí
  await driver.executeScript("document.querySelector('[data-card-name] strong').textContent = 'Velmi dlouhé jméno '.repeat(20)");
  const fit = await driver.executeScript(`
    const n = document.querySelector('[data-card-name]').getBoundingClientRect(), t = document.querySelector('.detail').getBoundingClientRect();
    const s = document.querySelector('[data-card-name] strong');
    return { inside: n.right <= t.right + 1 && Math.abs(n.top - t.top) <= 1, cut: s.scrollWidth > s.clientWidth };`);
  assert.deepEqual(fit, { inside: true, cut: true });
  assert.equal(await box(), before);

  // políčko, na které se přejde tabulátorem, pod proužkem nezůstane
  await driver.executeScript(`
    const d = document.querySelector('.detail'), i = d.querySelector('input[placeholder="Příjmení"]');
    d.scrollTop += i.getBoundingClientRect().top - d.getBoundingClientRect().top - 4;
    d.querySelector('input[placeholder="Jméno"]').focus({ preventScroll: true });`);
  await driver.actions().sendKeys(Key.TAB).perform();
  await driver.wait(
    () => driver.executeScript("const a = document.activeElement; return a.placeholder === 'Příjmení' && a.getBoundingClientRect().top >= document.querySelector('[data-card-name]').getBoundingClientRect().bottom"),
    3000,
    "políčko zůstalo pod proužkem se jménem",
  );

  await (await el(NAME)).click();
  await gone(NAME);
  // na stromu jméno karty nezůstane
  await driver.executeScript("const d = document.querySelector('.detail'); d.scrollTop = d.scrollHeight");
  await el(NAME);
  await click(By.css("[data-view=tree]"));
  await gone(NAME);
  await click(By.css("[data-view=card]"));
  await el(containing("Osoba12", "h1"));
});

test("návrat karty nahoru nezastaví kontrola údajů, která doběhne během posouvání", async () => {
  // kontrola proběhne asi 300 ms po otevření osoby, kliknutí na proužek chvíli před ní
  const left = await driver.executeAsyncScript(`
    const done = arguments[arguments.length - 1], sleep = (ms) => new Promise((f) => setTimeout(f, ms));
    (async () => {
      const left = [];
      for (const [n, wait] of [[20, 190], [21, 220], [22, 250], [23, 280]]) {
        document.querySelector("ul.people button[data-name*='Osoba" + n + "']").click();
        while (!document.querySelector("h1")?.textContent.includes("Osoba" + n)) await sleep(5);
        const opened = performance.now(), d = document.querySelector(".detail");
        d.querySelector('input[placeholder="Příjmení"]').focus({ preventScroll: true });
        d.scrollTop = d.scrollHeight;
        while (!document.querySelector("[data-card-name]")) await sleep(5);
        await sleep(Math.max(0, wait - (performance.now() - opened)));
        document.querySelector("[data-card-name]").click();
        await sleep(1500);
        if (document.querySelector("[data-card-name]")) left.push([n, d.scrollTop]);
      }
      done(left);
    })();`);
  assert.deepEqual(left, []);
});

test("kompaktní vzhled v Nastavení", async () => {
  await driver.manage().window().setRect({ width: 1280, height: 800 });
  const pad = () => driver.executeScript("return parseFloat(getComputedStyle(document.querySelector('.detail')).paddingTop)");
  const normal = await pad();
  await click(By.css("button[title='Nastavení']"));
  const option = await inModal(By.css("[data-density-option='compact']"));
  await driver.executeScript("arguments[0].scrollIntoView({ block: 'center' }); arguments[0].click()", option);
  const close = await inModal(By.xpath(".//button[normalize-space(.)='Zavřít']"));
  await driver.executeScript("arguments[0].click()", close);
  await gone(By.css("[aria-modal]"));
  assert.equal(await driver.executeScript("return document.documentElement.dataset.density"), "compact");
  assert.equal(await driver.executeScript("return localStorage.getItem('atavia.density')"), "compact");
  const compact = await pad();
  assert.ok(compact < normal, `${compact} < ${normal}`);
});
