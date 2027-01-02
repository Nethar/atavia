// Pomůcky pro snímky do nápovědy: otevření ukázkového rodokmenu, výřez okna a očíslované rámečky.
// Scénáře jsou v souborech vedle (window.mjs, card.mjs …), spouští je shots.test.mjs.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { WebElement } from "selenium-webdriver";
import { By, byText, click, containing, driver, el, Key, modal, settled } from "../../e2e/helpers.mjs";
import { inTop } from "../../e2e/records.mjs";
import { LANG, label, names, translateCss, translateXPath } from "../lang.mjs";
import { gedcom } from "./trees.mjs";

export const OUT = process.env.HELP_SHOTS_OUT ?? "/tmp/atavia-napoveda";
export const wait = (ms) => new Promise((r) => setTimeout(r, ms));
export const js = (code, ...args) => driver.executeScript(code, ...args);
/** Stránka smyšlené matriky (../register-page.jpg), nebo její část `area` [x, y, w, h]; `shade` odliší různé strany. */
export async function scan(name, { area = [0, 0, 2400, 1596], width = area[2], shade = 0, source = "../register-page.jpg" } = {}) {
  const image = readFileSync(new URL(source, import.meta.url), "base64");
  const data = await driver.executeAsyncScript(
    `const [image, [x, y, w, h], width, shade, done] = arguments, i = new Image();
     i.onload = () => {
       const c = Object.assign(document.createElement("canvas"), { width, height: Math.round((h * width) / w) }), g = c.getContext("2d");
       g.drawImage(i, x, y, w, h, 0, 0, c.width, c.height);
       if (shade) { g.fillStyle = "rgba(110, 70, 20, " + shade + ")"; g.fillRect(0, 0, c.width, c.height); }
       done(c.toDataURL("image/jpeg", 0.85).split(",")[1]);
     };
     i.src = "data:image/jpeg;base64," + image;`,
    image, area, width, shade,
  );
  const file = path.join(os.tmpdir(), name);
  writeFileSync(file, Buffer.from(data, "base64"));
  return file;
}
/** Řádek smyšlené matriky: pořadí zápisu na stránce od nuly (Jindřich je 3). */
export const line = (n) => [84, 180 + n * 192, 2230, 190];
/** Nakreslí skupinovou fotku: postavy vedle sebe, `people` jsou jejich [poloha, výška, barva šatů]. */
export async function drawPeople(file, width, height, people, back = ["#6f8a78", "#55705f"]) {
  const data = await js(
    `const [width, height, people, back] = arguments, c = Object.assign(document.createElement("canvas"), { width, height }), g = c.getContext("2d");
     const fill = g.createLinearGradient(0, 0, 0, height); back.forEach((b, i) => fill.addColorStop(i, b)); g.fillStyle = fill; g.fillRect(0, 0, width, height);
     const oval = (x, y, rx, ry, color, from = 0, to = Math.PI * 2) => { g.fillStyle = color; g.beginPath(); g.ellipse(x, y, rx, ry, 0, from, to); g.fill(); };
     for (const [cx, cy, r, color] of people) {
       oval(cx, cy + 3.4 * r, 1.75 * r, 2.2 * r, color); g.fillStyle = color; g.fillRect(cx - 1.75 * r, cy + 3.3 * r, 3.5 * r, height);
       g.fillStyle = "#d3a586"; g.fillRect(cx - 0.3 * r, cy + 0.7 * r, 0.6 * r, 0.8 * r);
       oval(cx, cy, 0.8 * r, r, "#e0b496"); oval(cx, cy - 0.675 * r, 0.85 * r, 0.475 * r, "#3c2819", Math.PI);
       for (const s of [-1, 1]) {
         const ex = cx + s * 0.367 * r;
         oval(ex, cy - 0.283 * r, 0.167 * r, 0.083 * r, "#fff"); oval(ex, cy - 0.283 * r, 0.083 * r, 0.067 * r, "#281e14");
         g.fillStyle = "#3c281e"; g.fillRect(ex - 0.2 * r, cy - 0.558 * r, 0.4 * r, 0.05 * r);
       }
       g.fillStyle = "#c8967d"; g.beginPath(); g.moveTo(cx, cy - 0.167 * r); g.lineTo(cx + 0.117 * r, cy + 0.2 * r); g.lineTo(cx - 0.117 * r, cy + 0.2 * r); g.fill();
       oval(cx, cy + 0.442 * r, 0.333 * r, 0.14 * r, "#963c3c", 0, Math.PI);
     }
     return c.toDataURL("image/jpeg", 0.9).split(",")[1]`,
    width, height, people, back,
  );
  writeFileSync(file, Buffer.from(data, "base64"));
  return file;
}
/** Příkaz jádra; chyba skončí výjimkou. */
export async function invoke(command, args = {}) {
  const r = await driver.executeAsyncScript(
    "const d = arguments[2]; window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((ok) => d({ ok }), (e) => d({ error: String(e?.message ?? e) }))",
    command,
    args,
  );
  if (r.error) throw new Error(`${command}: ${r.error}`);
  return r.ok;
}
export const esc = async () => {
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await wait(300);
};
const SPECIAL = /[\uE000-\uF8FF]/;
const insert = (text) => js("document.execCommand('insertText', false, arguments[0])", text);
// Text se vkládá najednou: psaní po klávesách je ve víc oknech najednou nespolehlivé (Xvfb ztrácí háčky a velká písmena).
const nativeKeys = WebElement.prototype.sendKeys;
WebElement.prototype.sendKeys = async function (...parts) {
  for (const part of parts.map(String))
    if (SPECIAL.test(part) || (await this.getAttribute("type")) === "file") await nativeKeys.call(this, part);
    else {
      await js("if (document.activeElement !== arguments[0]) { arguments[0].focus(); const n = arguments[0].value?.length; try { arguments[0].setSelectionRange(n, n) } catch { /* číslo nebo datum */ } }", this);
      await insert(part);
    }
};
/** Napíše text nebo zmáčkne klávesy tam, kde je kurzor. */
export async function keys(...parts) {
  for (const part of parts.map(String)) {
    if (SPECIAL.test(part)) await driver.actions().sendKeys(part).perform();
    else await insert(part);
  }
}
/** Klik skriptem: i na prvek, který je zrovna mimo okno nebo zakrytý. */
export const poke = async (locator) => js("arguments[0].click()", await el(locator));
/** Přepíše hodnotu políčka nebo výběru. */
export const put = (e, value) =>
  js("const t = arguments[0]; t.value = arguments[1]; t.dispatchEvent(new Event('input', { bubbles: true })); t.dispatchEvent(new Event('change', { bubbles: true }))", e, value);
export const blur = () => js("document.activeElement?.blur()");
export const resize = async (width = 1440, height = 900) => {
  await driver.manage().window().setRect({ width, height });
  await wait(400);
};
export const store = (values) =>
  js("for (const [k, v] of Object.entries(arguments[0])) v === null ? localStorage.removeItem(k) : localStorage.setItem(k, typeof v === 'string' ? v : JSON.stringify(v))", values);

// ── rodokmeny ──
export const HOME = path.join(os.homedir(), "Rodokmeny");
export const file = (name) => path.join(HOME, `${name}.atavia`);
/** Založí rodokmen ze smyšlených dat (trees.mjs) a vrátí jeho cestu. */
export async function create(name, tree = name, folder = HOME) {
  mkdirSync(folder, { recursive: true });
  const [ged, saved] = [path.join(os.tmpdir(), `${name}.ged`), path.join(folder, `${name}.atavia`)];
  rmSync(saved, { force: true });
  writeFileSync(ged, gedcom(tree, os.tmpdir()));
  await invoke("gedcom_import", { path: ged, options: {}, saveTo: saved });
  return saved;
}
/** Otevře rodokmen; `fresh` ho napřed založí znovu. `settings` jsou hodnoty v localStorage. */
export async function load(name, { fresh = true, settings = {}, tree = name } = {}) {
  await invoke("close_tree").catch(() => {});
  for (const n of [name, "Telč"]) names.add(n);
  if (fresh) await create(name, tree);
  await store({ ...CLEAN, recentFiles: [{ path: file(name), name }], openLastOnStart: "true", ...settings });
  await driver.navigate().refresh();
  await el(containing(name, "header"), 15000);
  await el(By.css("ul.people button, [data-list-strip], .tree"));
  await hide();
  await settled();
}
/** Nastavení, které by předchozí snímek přenesl do dalšího. */
const CLEAN = Object.fromEntries(["treeLook", "treeBox", "treeBoxWedding", "sideBar", "atavia.theme", "atavia.scheme", "statsTab", "atavia.media", "atavia.video", "fanLook", "pdfPagesView", "kinLegend"].map((k) => [k, null]));
CLEAN["atavia.tips.seen"] = ["tree", "view"];
// rodiny v seznamu rozbalené: osoby se vybírají kliknutím v seznamu
CLEAN.listFamilies = "open";
const hide = () =>
  js("if (!document.getElementById('hide-update')) { const s = document.createElement('style'); s.id = 'hide-update'; s.textContent = 'header button.update, .toast:not([data-keep]) { display: none !important }'; document.head.append(s) }");

/** Otevře kartu osoby ze seznamu. */
export async function go(surname, given) {
  names.add(`${given} `);
  await click(By.css("[data-view=card]"));
  const person = By.xpath(`//ul[contains(@class,'people')]//button[contains(@data-name,'${given}')][contains(@data-name,'${surname}')]`);
  await js("arguments[0].scrollIntoView({ block: 'nearest' })", await el(person));
  await click(person);
  await el(containing(`${given} `, "h1"));
  await settled();
}
/** Nabídka ⋯ Další na kartě, položka podle textu. */
export const b = (text) => By.xpath(`.//button[normalize-space(.)=${JSON.stringify(text)}]`);
/** Klepne na tlačítko v nejvyšším okně. */
export const mb = async (text) => (await inTop(b(text))).click();
/** Zavře všechna otevřená okna. */
export async function closeAll() {
  for (let i = 0; i < 4 && (await driver.findElements(By.css("[aria-modal]"))).length; i++) {
    const open = await driver.findElements(By.css("[aria-modal]"));
    const buttons = await open.at(-1).findElements(By.xpath(`.//button[normalize-space(.)="Zrušit"] | .//button[normalize-space(.)="Zavřít"] | .//button[@aria-label="Zavřít"]`));
    if (buttons.length) await js("arguments[0].click()", buttons[0]);
    else await esc();
    await wait(400);
    const drop = await driver.findElements(By.xpath(`//button[normalize-space(.)="Zahodit"]`));
    if (drop.length) await js("arguments[0].click()", drop[0]);
    await wait(200);
  }
}
/** Otevřené okno je načtené. */
export async function opened(ms = 600) {
  await modal();
  await settled();
  await wait(ms);
}

// ── strom ──
export const tab = async () => {
  await click(By.css("[data-view=tree]"));
  await el(By.css(".tree svg g.node, .fan svg, .views svg"));
  await wait(600);
};
export const fit = async () => {
  await click(byText("Celý strom", "button"));
  await wait(1100);
};
export async function panel(on) {
  const open = (await driver.findElements(By.css("aside.tree-settings"))).length > 0;
  if (open !== on) await click(By.css("[data-tree-settings]"));
  await wait(500);
}
/** Počet generací v `which`-tém počítadle nad stromem. */
export async function generations(n, which = 0) {
  for (let i = 0; i < 20; i++) {
    const done = await js(
      `const s = document.querySelectorAll(".toolbar .stepper")[arguments[1]], now = Number(s.querySelector(".count").dataset.shown);
       const b = s.querySelectorAll("button")[now > arguments[0] ? 0 : 2];
       if (now === arguments[0] || b.disabled) return true; b.click(); return false`, n, which);
    await wait(450);
    if (done) return;
  }
}

// ── snímek ──
const TOOLS = `
const find = (q) => {
  if (!/^[(/]/.test(q)) return [...document.querySelectorAll(q)];
  const r = document.evaluate(q, document, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null);
  return Array.from({ length: r.snapshotLength }, (_, i) => r.snapshotItem(i));
};
const rect = (qs, all) => {
  let els = qs.flatMap(find).filter((e) => { const b = e.getBoundingClientRect(); return b.width > 0 && b.height > 0; });
  if (!all) els = els.slice(0, 1);
  if (!els.length) throw new Error("nenalezeno: " + qs.join(" | "));
  const rs = els.map((e) => e.getBoundingClientRect());
  const x = Math.min(...rs.map((r) => r.left)), y = Math.min(...rs.map((r) => r.top));
  return { x, y, w: Math.max(...rs.map((r) => r.right)) - x, h: Math.max(...rs.map((r) => r.bottom)) - y };
};`;
const MARK = `
for (const it of arguments[0]) {
  const r = rect(it.q, it.all), p = it.pad ?? 4;
  // co přečnívá přes posuvnou část okna, není vidět, rámeček končí s ní
  for (let e = it.q.flatMap(find)[0]?.parentElement; e; e = e.parentElement)
    if (/auto|scroll/.test(getComputedStyle(e).overflowY) && e !== document.scrollingElement) {
      const c = e.getBoundingClientRect(), end = Math.min(r.y + r.h, c.bottom - p);
      r.h = Math.max(end - r.y, 10);
      break;
    }
  const add = (style, text = "") => {
    const e = Object.assign(document.createElement("div"), { className: "help-mark", textContent: text });
    Object.assign(e.style, { position: "fixed", boxSizing: "border-box", zIndex: 99999, pointerEvents: "none", ...style });
    document.body.append(e);
  };
  if (!it.bare) add({ left: r.x - p + "px", top: r.y - p + "px", width: r.w + 2 * p + "px", height: r.h + 2 * p + "px",
    border: "3px solid #e8590c", borderRadius: "10px", boxShadow: "0 0 0 2px rgba(255,255,255,.7)" });
  if (it.n == null) continue;
  const cx = it.bare ? r.x - p - 30 : it.right ? r.x + r.w + p - 12 : r.x - p - 12, cy = it.bare ? r.y + r.h / 2 - 14 : it.below ? r.y + r.h + p - 10 : r.y - p - 12;
  add({ left: Math.max(2, Math.min(innerWidth - 30, cx)) + "px", top: Math.max(2, cy) + "px", width: "24px", height: "24px", borderRadius: "50%",
    boxSizing: "content-box", background: "#e8590c", color: "#fff", font: "700 14px/24px system-ui, sans-serif", textAlign: "center",
    border: "2px solid #fff", boxShadow: "0 1px 3px rgba(0,0,0,.3)" }, it.n);
}`;
const translated = (q) => [q].flat().map((s) => (LANG === "cs" ? s : /^[(/]/.test(s) ? translateXPath(s) : translateCss(s)));

/** Kde na obrazovce jsou prvky `q` (všechny dohromady). */
export const place = (q) => js(TOOLS + "return rect(arguments[0], true)", translated(q));
/**
 * Snímek části okna: `region` je „full“, CSS nebo XPath (i víc), nebo { x, y, w, h }.
 * Snímky „jméno.1“, „jméno.2“ … složí shoot.sh do jednoho, `title` je nápis nad dílem.
 * `marks`: rámečky { q: co, n: číslo, all: kolem všech nalezených, right/below: kde je číslo, pad: odstup, bare: jen číslo vlevo bez rámečku }.
 */
export async function shot(name, region = "[aria-modal]", marks = [], margin = 0, title) {
  await hide();
  await settled();
  await wait(400);
  // co sahá mimo okno, se posune doprostřed
  if (typeof region === "string" ? region !== "full" : Array.isArray(region)) {
    const r = await place(region);
    const seen = await js("return [arguments[0] >= 0, arguments[1] <= innerHeight]", r.y, r.y + r.h);
    if (!seen.every(Boolean)) {
      await js(TOOLS + "arguments[0].flatMap(find).filter((e) => e.offsetHeight).at(arguments[1])?.scrollIntoView({ block: 'center' })", translated(region), seen[1] ? 0 : -1);
      await wait(300);
    }
  }
  // cesty k souborům bez složky, ve které fotí program
  await js(
    `const w = document.createTreeWalker(document.body, 4);
     while (w.nextNode()) if (w.currentNode.data.includes(arguments[0])) w.currentNode.data = w.currentNode.data.replaceAll(arguments[0], "/home/user")`,
    os.homedir(),
  );
  await js(TOOLS + MARK, marks.map((m) => ({ ...m, q: translated(m.q) })));
  // než se rámečky vykreslí
  await driver.executeAsyncScript("const d = arguments[0]; requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(d, 60)))");
  const r = region === "full" ? await js("return { x: 0, y: 0, w: innerWidth, h: innerHeight }") : region.w ? region : await place(region);
  mkdirSync(OUT, { recursive: true });
  writeFileSync(path.join(OUT, `${name}.png`), await driver.takeScreenshot(), "base64");
  writeFileSync(path.join(OUT, `${name}.json`), JSON.stringify({ rect: [r.x - margin, r.y - margin, r.x + r.w + margin, r.y + r.h + margin], title }));
  await js("document.querySelectorAll('.help-mark').forEach((e) => e.remove())");
}
export { label };
