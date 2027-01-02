// Hlavní okno: lišta, seznam osob, levý pruh, nabídky, Najít, Nastavení.
import { By, byText, cardMore, click, driver, el, Key, menu } from "../../e2e/helpers.mjs";
import { rmSync } from "node:fs";
import os from "node:os";
import { data, names } from "../lang.mjs";
import { blur, esc, file, go, invoke, js, keys, load, opened, place, poke, put, resize, shot, store, wait } from "./kit.mjs";

const top = (name) => `//*[@role='menubar']//button[contains(@class,'top')][normalize-space(text()[1])='${name}']`;
const open = (tree = "Rozrostlí", settings = {}) => load("Dvořákovi", { tree, settings });
const actions = (...list) => ({ sideBar: { thin: false, actions: list } });
const search = async (text) => {
  const e = await el(By.css(".list-head input.search"));
  await e.sendKeys(Key.chord(Key.CONTROL, "a"), Key.BACK_SPACE);
  if (text) await e.sendKeys(text);
  await wait(500);
};
const closePanel = () => click(By.css("[data-panel] button[aria-label='Zavřít']"));
/** Nejvyšší posunutí karty tak, aby jméno zůstalo jen v proužku nad ní. */
const scrollCard = (past) =>
  js("const d = document.querySelector('.detail'); d.scrollTop = 0; if (arguments[0]) d.scrollTop = document.querySelector('h1').getBoundingClientRect().bottom - d.getBoundingClientRect().top + 130", past);

export default {
  async lista() {
    await open("Dvořákovi");
    await go("Dvořák", "Petr");
    await cardMore("Nastavit jako domovskou osobu");
    await go("Beneš", "Anna");
    await go("Dvořák", "Jindřich");
    const h = await place("header");
    await shot("lista", { x: 0, y: 0, w: h.w, h: h.h + 22 }, [
      { q: "[role=menubar]", n: 1, below: true },
      { q: ["header button[aria-label='Zpět']", "header button[aria-label='Znovu']"], all: true, n: 2, below: true },
      { q: ["header button[aria-label^='Zpět (']", "header button[aria-label^='Vpřed (']", "header button.home"], all: true, n: 3, below: true },
      { q: ["header .tree-name", "header .saved"], all: true, n: 4, below: true },
      { q: "header button.find", n: 5, below: true },
    ]);
    await shot("karta-rodina", "section.person", [], 14);
  },
  async okno() {
    await open("Dvořákovi");
    await go("Beneš", "Anna");
    await go("Dvořák", "Jindřich");
    await shot("okno", "full", [
      { q: "[role=menubar]", n: 1 },
      { q: ".list-head", n: 2 },
      { q: ".list-tools .sort-button", n: 3, right: true },
      { q: "[data-view]", all: true, n: 4, right: true },
      { q: "section.person div.edit", n: 5 },
      { q: ".card-editor .events button.summary", all: true, n: 6 },
    ]);
    await js("document.querySelector('button.more[aria-haspopup=menu]').click()");
    await el(By.css("[role=menu]"));
    await shot("karta-dalsi", ["section.person", "[role=menu]"], [
      { q: "//section[contains(@class,'person')]/div[contains(@class,'edit')]/button[not(contains(@class,'more'))]", all: true, n: 1 },
      { q: ["button.more[aria-haspopup=menu]", "[role=menu]"], all: true, n: 2, right: true },
    ], 16);
    await esc();
  },
  async karta() {
    await open("Dvořákovi");
    await go("Dvořák", "Petr");
    await cardMore("Nastavit jako domovskou osobu");
    await go("Dvořák", "Jindřich");
    await resize(1440, 810);
    await driver.actions().move({ x: 700, y: 790, origin: "viewport" }).perform();
    await shot("karta-sloupce", "full");
    await resize();
    await scrollCard(true);
    await wait(500);
    await shot("karta-jmeno", { x: 0, y: 0, w: 1440, h: 528 });
    await scrollCard(false);
  },
  async "seznam-skryty"() {
    await open("Dvořákovi");
    await go("Beneš", "Anna");
    await go("Dvořák", "Jindřich");
    await click(By.css("[data-list-toggle]"));
    await wait(800);
    await shot("seznam-skryty", "full", [{ q: "[data-list-toggle]", right: true }]);
    const at = await js("const r = (q) => document.querySelector(q).getBoundingClientRect(), o = r('[data-section=person]'); return { x: Math.round(o.left + 260), y: Math.round(o.bottom - 20) }");
    await driver.actions().move({ origin: await el(By.css("[data-section=parents] > h2")) }).press().move({ origin: "pointer", x: 10, y: 10 }).move(at).perform();
    await wait(300);
    await shot("karta-presun", "full");
    await keys(Key.ESCAPE);
    await driver.actions().release().perform();
    await click(By.css("[data-list-toggle]"));
  },
  async seznam() {
    await open("Dvořákovi");
    await go("Dvořák", "Jindřich");
    await search("josef 18");
    await shot("seznam", [".list-head", ".list-tools", "ul.people li"], [
      { q: ".list-head input.search", n: 1 },
      { q: "li.group", n: 2 },
      { q: "//span[contains(@class,'dates')][contains(.,' · ')]", n: 3, right: true },
      { q: ".list-tools .sort-button", n: 4, right: true },
    ], 14);
    await search("");
  },
  async "seznam-rodiny"() {
    await open("Dvořákovi");
    await go("Beneš", "Anna");
    await click(By.css("button.fold"));
    await js("document.querySelector('ul.people').scrollTop = 0");
    const head = await place(".list-tools");
    const area = { x: Math.round(head.x), y: Math.round(head.y) - 4, w: Math.round(head.w), h: 420 };
    await shot("seznam-rodiny", { ...area, h: 290 });
    await click(By.css(".sort-button"));
    await shot("seznam-nabidka", area);
    await click(By.css(".sort-button"));
    await click(By.css("button.fold"));
  },
  async "nabidka-osoby"() {
    await open("Dvořákovi");
    const item = (given) => el(By.xpath(`//ul[contains(@class,'people')]//button[contains(@data-name,'${given}')]`));
    const pin = async (given) => {
      await driver.actions().contextClick(await item(given)).perform();
      await click(By.xpath("//*[@role='menu']//button[normalize-space(.)='Připnout']"));
      await wait(500);
    };
    await go("Dvořák", "Petr");
    await pin("Jaroslav");
    const tools = await place(".list-tools");
    const first = { x: tools.x, y: tools.y + tools.h + 8 };
    await driver.actions().contextClick(await item("Jindřich")).perform();
    await el(By.css("[role=menu]"));
    const m = await place("[role=menu]");
    await shot("nabidka-osoby", { x: first.x - 4, y: first.y - 4, w: m.x + m.w + 8 - first.x, h: m.y + m.h + 14 - first.y });
    await esc();
    await pin("Anna");
    const [head, list] = [await place(".list-head"), await place("ul.people")];
    await shot("pripnute-osoby", { x: head.x - 4, y: head.y - 6, w: list.w + 12, h: 485 });
  },
  async nabidky() {
    await open("Dvořákovi");
    await go("Dvořák", "Jindřich");
    for (const [name, title] of [["nabidky.1", "Soubor"], ["nabidky.2", "Kontrola"], ["nabidky.3", "Tisk a export"], ["export-menu", "Tisk a export"], ["prehledy", "Přehledy"]]) {
      await menu(title);
      await el(By.css("[role=menu]"));
      await shot(name, [top(title), ".drop"], [], 6);
      await esc();
    }
  },
  async "rychly-skok"() {
    await open("Dvořákovi");
    await click(By.css("header button.find"));
    await (await el(By.css(".jump input"))).sendKeys(data("vytisk"));
    await wait(900);
    await js("document.querySelector('.jump input').select()");
    await shot("rychly-skok", ".jump");
    await esc();
  },
  async "levy-pruh"() {
    await open("Dvořákovi", actions("evidence", "fan", "web", "merge"));
    await go("Beneš", "Anna");
    await go("Dvořák", "Jindřich");
    await shot("levy-pruh", "full", [
      { q: "[data-view]", all: true, n: 1, right: true },
      { q: ["[data-action]", "[data-pick-actions]"], all: true, n: 2, right: true },
      { q: "[data-list-toggle]", n: 3, right: true },
      { q: "[data-side-bar] [data-settings]", n: 4, right: true },
      { q: "[data-bar-width]", n: 5, right: true },
    ]);
    await click(By.css("[data-pick-actions]"));
    await wait(400);
    await shot("moje-tlacitka", "full");
    await esc();
  },
  async "dalsi-tlacitka"() {
    await open("Dvořákovi", actions("evidence", "fan", "web", "gedcom", "backup", "stats", "map", "media", "print", "anniversaries"));
    await resize(1280, 800);
    await go("Dvořák", "Jindřich");
    await click(By.css("[data-more-actions]"));
    await wait(400);
    await shot("dalsi-tlacitka", { x: 0, y: 190, w: 400, h: 580 });
    await esc();
  },
  async citelny() {
    await open("Dvořákovi", { "atavia.theme": "citelny" });
    await go("Dvořák", "Jindřich");
    await shot("citelny", "full");
  },
  async nastaveni() {
    await open("Dvořákovi");
    await click(By.css("[data-settings]"));
    await opened();
    await blur();
    await shot("nastaveni");
  },
  async hledat() {
    await open("Dvořákovi");
    await go("Dvořák", "Jindřich");
    await menu("Úpravy", "Podrobné hledání…");
    await (await el(By.css("[data-panel] .what input"))).sendKeys("Telč");
    await put(await el(By.css("[data-panel] .years input")), "1840");
    await put(await el(By.css("[data-panel] .years input:last-of-type")), "1900");
    await wait(1200);
    await click(By.xpath("(//ul[contains(@class,'hits')]//li//button)[1]"));
    await wait(500);
    await shot("hledat", "full", [
      { q: "[data-panel] .what input", n: 1 },
      { q: "[data-panel] .years", n: 2 },
      { q: "[data-panel] .chips", n: 3 },
      { q: "[data-panel] ul.hits", n: 4 },
    ]);
    await closePanel();
  },
  async vyroci() {
    await open("Dvořákovi");
    await go("Beneš", "Anna");
    await go("Dvořák", "Jindřich");
    await menu("Přehledy", "Výročí a kalendář");
    await put(await el(By.css("[data-panel] input[type=date]")), "2026-03-01");
    await wait(700);
    // WebKit v Linuxu píše datum americky, v počítači čtenáře bude podle jeho jazyka
    await js("const i = document.querySelector('[data-panel] input[type=date]'); i.style.width = i.offsetWidth + 'px'; i.type = 'text'; i.value = arguments[0]",
      { en: "01/03/2026", sk: "01.03.2026" }[process.env.TUTORIAL_LANG] ?? "01.03.2026");
    await shot("vyroci", "full");
    await poke(byText("Kalendář na rok", "button"));
    await poke(byText("Náhled a tisk…", "button"));
    await put(await el(By.css("[aria-modal] input[type=number]")), "2027");
    // všechna výročí a měsíce za sebou, ať je na první stránce co vidět
    await js("const b = [...document.querySelectorAll('[aria-modal] input[type=checkbox]')]; b.forEach((c, i) => c.checked === (i === 0) && c.click())");
    await wait(900);
    await el(By.css("[data-pdf-pages='ready'] img"));
    await wait(500);
    await shot("kalendar-na-zed", "[aria-modal]");
    await esc();
    await closePanel();
    await menu("Tisk a export", "Formuláře osob (PDF)…");
    await el(By.css("[data-pdf-pages='ready'] img"));
    await wait(500);
    await shot("formulare-osob", "[aria-modal]");
    await esc();
  },
  async start() {
    await open();
    names.add("Dvořákovi z Telče");
    await invoke("close_tree");
    const recent = ["Rodokmeny", data("Záloha 2025")].map((folder) => ({ path: `${os.homedir()}/${folder}/Dvořákovi z Telče.atavia`, name: "Dvořákovi z Telče" }));
    await store({ recentFiles: recent, openLastOnStart: "false" });
    await driver.navigate().refresh();
    await el(By.css(".recent li"), 15000);
    await js("const i = document.querySelector('.recent .auto input'); if (!i.checked) i.click()");
    await shot("start", ".empty", [
      { q: ".start-buttons button", n: 1, bare: true },
      { q: ".recent h2", n: 2, bare: true },
      { q: ".recent .auto", n: 3, bare: true },
      { q: ".empty .restore", n: 4, bare: true },
    ], 40);
  },
  async "soubor-chybi"() {
    await load("Dvořákovi");
    await wait(1500); // první záloha vzniká po otevření
    await invoke("close_tree");
    rmSync(file("Dvořákovi"));
    await driver.navigate().refresh();
    await el(By.css(".missing button.primary"), 15000);
    await wait(500);
    await shot("soubor-chybi", ".missing", [], 14);
  },
  async problem() {
    await open();
    await js(`const real = window.fetch;
      window.fetch = async (url, options) => {
        const response = await real(url, options);
        if (!String(url).endsWith("/person_card")) return response;
        const card = { ...(await response.json()), events: null };
        return new Response(JSON.stringify(card), { status: response.status, headers: response.headers });
      };`);
    await click(By.xpath("//ul[contains(@class,'people')]//button[contains(@data-name,'Jindřich')]"));
    await el(By.css("[data-problem]"));
    await wait(500);
    await shot("problem", "[data-problem]", [], 20);
    await driver.navigate().refresh();
  },
};
