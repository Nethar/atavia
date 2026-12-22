// Počet generací ve stromu: „4 z 11“ na liště, všechny generace jedním kliknutím, pohled se
// oddálí tak, aby byly přidané osoby vidět, a každá akce plynulý přesun zastaví. Data jsou syntetická.
import { after, test } from "node:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, driver, clickSvg, el, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-generations-"));
const ged = path.join(dir, "linie.ged");
const saved = path.join(dir, "Linie.atavia");

// dvanáct generací otců: Muž1 až Muž12 (nad první osobou jich je jedenáct)
const COUNT = 12;
const lines = ["0 HEAD", "1 GEDC", "2 VERS 5.5.1", "1 CHAR UTF-8"];
for (let i = 1; i <= COUNT; i++) {
  lines.push(`0 @I${i}@ INDI`, `1 NAME Muž${i} /Dlouhý/`, "1 SEX M");
  if (i < COUNT) lines.push(`1 FAMC @F${i}@`);
  if (i > 1) lines.push(`1 FAMS @F${i - 1}@`);
}
for (let i = 1; i < COUNT; i++) lines.push(`0 @F${i}@ FAM`, `1 HUSB @I${i + 1}@`, `1 CHIL @I${i}@`);
writeFileSync(ged, [...lines, "0 TRLR"].join("\n") + "\n");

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

const invoke = (cmd, args) =>
  driver.executeAsyncScript(
    "const done = arguments[arguments.length - 1];" +
      "window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then(() => done(null), (e) => done(String(e?.message ?? e)));",
    cmd,
    args,
  );
const listItem = (name) => By.xpath(`//ul[contains(@class,'people')]//button[contains(normalize-space(.), ${JSON.stringify(name)})]`);
const count = async () => (await driver.findElements(By.css("svg g.node"))).length;
const shown = () => driver.executeScript("return document.querySelector('.stepper .count')?.innerText.trim().split('\\n').pop().trim()");
const view = () => driver.executeScript("return document.querySelector('.canvas svg > g').getAttribute('transform')");
const press = async (css) => driver.executeScript("arguments[0].click()", await el(By.css(css)));
const MORE = "button[aria-label='O generaci předků více']";
const FEWER = "button[aria-label='O generaci předků méně']";
const waitFor = async (n, text) => {
  await driver.wait(async () => (await count()) === n && (await shown()) === text, 10000).catch(() => {});
  assert.deepEqual([await count(), await shown()], [n, text]);
};
/** Počká, až se pohled přestane hýbat. */
async function still() {
  let before = "";
  await driver.wait(async () => {
    const now = await view();
    const same = now === before;
    before = now;
    await driver.sleep(150);
    return same;
  }, 5000);
}
/** Obdélník boxu osoby a plochy na obrazovce. */
const rects = (name) =>
  driver.executeScript(
    `const g = [...document.querySelectorAll('svg g.node')].find((x) => x.textContent.includes(arguments[0] + ' '));
     const r = (e) => { const b = e.getBoundingClientRect(); return [b.left, b.top, b.right, b.bottom].map(Math.round); };
     return [r(g.querySelector('rect.box')), r(document.querySelector('.canvas'))];`,
    name,
  );
async function visible(name) {
  const [b, c] = await rects(name);
  assert.ok(b[0] >= c[0] && b[1] >= c[1] && b[2] <= c[2] && b[3] <= c[3], `${name} není vidět: ${b} v ${c}`);
}

test("všechny generace jedním kliknutím a zpět", async () => {
  assert.equal(await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved }), null);
  await driver.executeScript(
    "localStorage.setItem('recentFiles', JSON.stringify([{ path: arguments[0], name: 'Linie' }])); localStorage.setItem('openLastOnStart', 'true');",
    saved,
  );
  await driver.navigate().refresh();
  const first = By.xpath("//ul[contains(@class,'people')]//button[contains(normalize-space(.), 'Muž1') and not(contains(., 'Muž10')) and not(contains(., 'Muž11')) and not(contains(., 'Muž12'))]");
  await el(first, 20000);
  await click(first);
  await click(byText("Strom", "button"));
  await click(byText("Příbuzenstvo", "button"));
  await waitFor(5, "4 z 11");
  await still();

  // další generace: pohled se oddálí a nová osoba je vidět
  await press(MORE);
  await waitFor(6, "5 z 11");
  await still();
  await visible("Muž6");
  await visible("Muž1");

  // „všechny (11)“ na ploše vedle „další generace“, pak už obě tlačítka zmizí a + zešedne
  const all = await el(By.css("button[data-all=up]"));
  assert.equal((await all.getText()).trim(), "všechny (11)");
  await press("button[data-all=up]");
  await waitFor(12, "11 z 11");
  await still();
  await visible("Muž12");
  await visible("Muž1");
  assert.equal((await driver.findElements(By.css(".more.up"))).length, 0);
  assert.equal(await (await el(By.css(MORE))).isEnabled(), false);

  // klik na číslo vrátí původní počet, další klik ukáže zase všechny
  await press(".stepper .count");
  await waitFor(6, "5 z 11");
  await press(".stepper .count");
  await waitFor(12, "11 z 11");
  await press(FEWER);
  await waitFor(11, "10 z 11");
  await still();

  // ubrání generace pohled nezmění
  const before = await view();
  await press(FEWER);
  await waitFor(10, "9 z 11");
  await still();
  assert.equal(await view(), before);
});

test("přesun na jinou osobu je plynulý a kolečko ho zastaví", async () => {
  const center = async (name) => {
    const [b, c] = await rects(name);
    return Math.hypot((b[0] + b[2] - c[0] - c[2]) / 2, (b[1] + b[3] - c[1] - c[3]) / 2);
  };
  await clickSvg(await el(By.xpath("//*[name()='g'][contains(@class,'node')][contains(., 'Muž3 ')]//*[name()='rect'][contains(@class,'box')]")));
  await click(By.css("[data-tree-from]"));
  await el(By.xpath("//*[name()='g'][contains(@class,'node') and contains(@class,'root')][contains(., 'Muž3 ')]"));
  await still();
  assert.ok((await center("Muž3")) < 3, "hlavní osoba není uprostřed");

  for (const n of [8, 7, 6, 5, 4]) {
    await press(FEWER);
    await driver.wait(async () => (await shown()) === `${n} z 9`, 5000);
  }
  await still();
  // všechny generace a hned při přesunu kolečko: pohled zůstane, kde ho uživatel nechal
  const [stopped, later] = await driver.executeAsyncScript(`
    const done = arguments[arguments.length - 1];
    const get = () => document.querySelector('.canvas svg > g').getAttribute('transform');
    const start = get();
    document.querySelector(arguments[0]).click();
    const t0 = performance.now();
    const wait = () => {
      if (get() === start && performance.now() - t0 < 3000) return requestAnimationFrame(wait);
      const svg = document.querySelector('.canvas svg');
      svg.dispatchEvent(new WheelEvent('wheel', { deltaY: 40, bubbles: true, cancelable: true }));
      requestAnimationFrame(() => { const a = get(); setTimeout(() => done([a, get()]), 700); });
    };
    wait();`, "button[data-all=up]");
  assert.equal(later, stopped);
});
