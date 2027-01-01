// Karta osoby: údaje, události, příbuzní, portrét, zámek.
import path from "node:path";
import os from "node:os";
import { By, byText, cardMore, click, containing, driver, el, inModal, Key, menu } from "../../e2e/helpers.mjs";
import { inTop, openEvent, press, setTitle, windowsLeft } from "../../e2e/records.mjs";
import { data, names } from "../lang.mjs";
import { blur, closeAll, drawPeople, go, js, keys, load, mb, opened, place, poke, resize, shot, wait } from "./kit.mjs";

const PHOTO = data("Rodina 1935");
names.add(PHOTO);
const open = (tree = "Rozrostlí", settings = {}) => load("Dvořákovi", { tree, settings });
const event = (name) => `//div[contains(@class,'card-editor')]//div[contains(concat(' ',@class,' '),' event ')][.//*[contains(@class,'kind')][normalize-space(.)='${name}']]`;
const center = (e) => js("arguments[0].scrollIntoView({ block: 'center' })", e);
/** Přepíše údaj v rozbalené události a potvrdí ho. */
async function fill(locator, text, ...after) {
  const e = await el(locator);
  await e.click();
  await js("arguments[0].select()", e);
  await e.sendKeys(text, ...after);
  await wait(700);
}
/** Skupinová fotka rodiny. */
const familyPhoto = () =>
  drawPeople(path.join(os.tmpdir(), `${PHOTO}.jpg`), 1200, 640, [[170, 260, 62, "#3f5675"], [450, 215, 66, "#7a3f45"], [745, 200, 70, "#2f5b4a"], [1030, 255, 60, "#8a6a35"]]);

export default {
  async editor() {
    await open();
    await go("Dvořák", "Jindřich");
    await shot("editor", ["section.person", ".card-editor [data-pane=person]", ".card-editor [data-pane=events]", "section.parents"], [
      { q: ["//label[contains(.,'žijící')]", "//label[contains(.,'uzamčeno')]"], all: true, n: 1, right: true },
      { q: ["//div[contains(@class,'card-editor')]//input[@placeholder='Titul']", "//div[contains(@class,'card-editor')]//input[@placeholder='Titul za']"], all: true, n: 2 },
      { q: ".card-editor .events", n: 3 },
    ], 12);
  },
  async datum() {
    await open();
    await go("Dvořák", "Jindřich");
    await openEvent("Narození");
    const d = await el(By.css(".card-editor .events input.date"));
    await d.click();
    await d.sendKeys(Key.END);
    await el(By.css(".datefield .meaning"));
    await shot("datum", ["//div[contains(@class,'events')]//span[contains(@class,'datefield')]/ancestor::div[contains(@class,'event')][1]", ".datefield .chips"], [
      { q: ".datefield input.date", n: 1 },
      { q: ".datefield .chips", n: 2 },
      { q: ".datefield .meaning", n: 3, right: true },
    ], 24);
  },
  async "co-overit"() {
    await open();
    await go("Dvořák", "Petr");
    await openEvent("Narození");
    const date = By.xpath(`${event("Narození")}//input[contains(@class,'date')]`);
    await fill(date, "20.1.1870");
    await click(byText("neověřené", "button"));
    await js("arguments[0].focus()", await el(date));
    await wait(500);
    const r = await place([`${event("Narození")}//input[contains(@class,'date')]`, ".datefield .meaning", ".datefield .chips"]);
    await shot("k-overeni", { x: r.x - 125, y: r.y - 50, w: 470, h: r.h + 62 });
    await click(byText("neověřené", "button"));
    await wait(200);
    await click(byText("neověřené", "button"));
    await wait(400);
    await keys(data("datum je jen podle tety"), Key.TAB);
    await fill(By.xpath(`${event("Narození")}//input[@placeholder='Místo']`), "Tábor", Key.TAB);
    await blur();
    await wait(800);
    const [pane, link] = [await place(".card-editor [data-pane=events]"), await place(`(${event("Narození")}//*[contains(@class,'link')])[1]`)];
    await shot("co-overit", { x: pane.x, y: pane.y, w: pane.w, h: link.y + link.h + 6 - pane.y });
  },
  async kontrola() {
    await open();
    await go("Dvořák", "Jindřich");
    await openEvent("Pohřeb");
    await fill(By.xpath(`${event("Pohřeb")}//input[contains(@class,'date')]`), "1.11.1950", Key.TAB);
    await blur();
    await wait(1500);
    await shot("kontrola", [`${event("Pohřeb")}/preceding-sibling::*[1]`, event("Pohřeb")], [], 6);
  },
  async pribuzni() {
    await open("Dvořákovi");
    await resize(1060, 900);
    await go("Horák", "Věra");
    await js("document.querySelector('section.parents').scrollIntoView({ block: 'start' })");
    await wait(300);
    await shot("pribuzni.1", ["section.parents", "section.person"], [
      { q: "section.parents .pair", n: 1, pad: 3 },
      { q: "//section[contains(@class,'parents')]//button[contains(.,'Přidat sourozence')]", n: 2 },
    ], 10);
    const unions = "//h2[contains(.,'Partneři')]/parent::section";
    await center(await el(By.xpath(unions)));
    await wait(300);
    await shot("pribuzni.2", unions, [
      { q: `${unions}//button[normalize-space(.)='upravit']`, n: 5, right: true },
      { q: `${unions}//button[normalize-space(.)='+ Dítě']`, n: 3 },
      { q: `${unions}//button[contains(.,'Přidat partnera')]`, n: 4 },
    ], 10);
    await resize();
    await center(await el(By.xpath(unions)));
    // křížek u dítěte, jako když je nad ním myš
    await js("const w = [...document.querySelectorAll('span.wrap')].find((w) => w.textContent.includes('Petr Dvořák') && w.querySelector('.remove')); w.id = 'hover-chip'; w.querySelector('.remove').style.display = 'block'");
    await shot("odpojit", ["#hover-chip", "//span[contains(@class,'wrap')][contains(.,'Jana Dvořáková')]"], [{ q: "#hover-chip .remove", pad: 3, right: true }], 22);
  },
  async "pridat-otce"() {
    await open("Dvořákovi");
    await go("Beneš", "Anna");
    await poke(By.xpath("//section[contains(@class,'parents')]//button[contains(.,'Přidat otce')]"));
    await opened();
    await blur();
    await shot("pridat-otce", "[aria-modal]", [
      { q: ["//*[@aria-modal]//button[normalize-space(.)='Nová osoba']", "//*[@aria-modal]//button[normalize-space(.)='Osoba z rodokmenu']"], all: true, n: 1 },
      { q: "//*[@aria-modal]//input[@placeholder='Příjmení']", n: 2, right: true },
      { q: "//*[@aria-modal]//label[contains(.,'žijící')]", n: 3 },
      { q: "[aria-modal] .offer button", all: true, n: 4 },
      { q: "[aria-modal] input[data-main=place]", n: 5, right: true },
    ]);
  },
  async obdobi() {
    await open("Dvořákovi");
    await go("Beneš", "Anna");
    const part = (kind) => `.periods[data-kind="${kind}"]`;
    const add = async (kind, value) => {
      await poke(By.xpath(`//*[contains(@class,'periods')][@data-kind='${kind}']//button[normalize-space(.)='+ Přidat']`));
      const rows = await driver.findElements(By.css(`${part(kind)} input.main`));
      await rows.at(-1).sendKeys(value, Key.TAB);
      await wait(700);
    };
    const date = async (kind, n, name, value) => {
      const rows = await driver.findElements(By.css(`${part(kind)} .row.dates`));
      await rows[n].findElement(By.css(`input[aria-label="${name}"]`)).then((e) => e.sendKeys(value, Key.TAB));
      await wait(500);
    };
    await add("residence", "Zhoř 32");
    await date("residence", 0, "Datum", "1860");
    await add("occupation", data("voják u Radeckého"));
    await date("occupation", 0, "Datum", "1848");
    await poke(By.xpath("(//*[@data-kind='occupation']//button[normalize-space(.)='od–do'])[1]"));
    await wait(300);
    await date("occupation", 0, "Do", "1856");
    await poke(By.css(`${part("occupation")} [data-add-note]`));
    await keys(data("zraněn u Novary 1849"), Key.TAB);
    await wait(500);
    await add("occupation", data("chalupník"));
    await date("occupation", 1, "Datum", "1860");
    await poke(By.xpath("(//*[@data-kind='occupation']//button[@aria-label='Hlavní'])[1]"));
    await blur();
    await center(await el(By.css(part("education"))));
    await wait(500);
    await shot("obdobi", [part("residence"), part("education"), part("occupation")], [], 10);
  },
  async "kde-jsem-hledal"() {
    await open("Dvořákovi");
    await go("Dvořák", "Petr");
    const book = async (title) => {
      await click(By.css("[data-search-log] [data-source-picker]"));
      await click(By.xpath("//div[@role='listbox']//button[contains(normalize-space(.), '+ Nová kniha')]"));
      await opened(300);
      await setTitle(title);
      await press("Přidat");
      await windowsLeft(0);
      await wait(500);
    };
    await poke(byText("+ Kde už jsem hledal", "button"));
    await book(data("Matrika N Zhoř 1843–1892"));
    await keys("1850–1855", Key.TAB);
    await wait(500);
    await poke(By.xpath("//*[@data-search-log]//button[normalize-space(.)='+ Přidat knihu']"));
    await book(data("Matrika N Telč 1840–1860, svatba"));
    await click(By.xpath("(//*[@data-search-log]//select)[2]/option[@value='todo']"));
    await blur();
    await wait(800);
    const notes = "//*[@data-search-log]/ancestor::section[1]";
    await center(await el(By.css("[data-search-log]")));
    await shot("kde-jsem-hledal", notes, [], 10);
  },
  async zamek() {
    await open("Dvořákovi");
    await go("Dvořák", "Petr");
    await cardMore("Nastavit jako domovskou osobu");
    await go("Dvořák", "Jindřich");
    await menu("Rodokmen", "Údaje o rodokmenu");
    await wait(500);
    await click(By.css(".lock-toggle input"));
    await opened(300);
    await (await inModal(By.css('input[name="lock-new"]'))).click();
    await shot("zamek-okno", "(//*[@aria-modal])[last()]");
    await mb("Zamknout");
    await wait(1200);
    await closeAll();
    await go("Dvořák", "Jindřich");
    await shot("zamek", "full");
  },
  async smazano() {
    await open("Dvořákovi");
    await go("Dvořák", "Ludmila");
    await cardMore("Smazat osobu");
    await el(By.css(".toast"), 3000).catch(() => {});
    await js("document.querySelectorAll('.toast').forEach((t) => (t.dataset.keep = 1))");
    await shot("smazano", ".toast", [], 16);
  },
  async "hledat-online"() {
    await open("Dvořákovi");
    await go("Šimk", "Marie");
    await click(byText("Hledat online", "button"));
    await opened();
    await shot("hledat-online");
  },
  async vztah() {
    await open();
    await go("Dvořák", "Jaroslav");
    await click(By.xpath("//section[contains(@class,'person')]//button[normalize-space(.)='Příbuzní a vztahy']"));
    await opened();
    await mb("Vztah k jiné osobě");
    await wait(400);
    await click(By.xpath("//*[@aria-modal]//*[self::button or self::li][contains(normalize-space(.),'Božena')][contains(.,'1863')]"));
    await wait(800);
    await shot("vztah");
  },
  async "portret-vyrez"() {
    await open("Dvořákovi");
    await go("Dvořák", "Jaroslav");
    await js("window.__mediaPick = arguments[0]", [await familyPhoto()]);
    await click(By.css("section.person .portrait-button"));
    await wait(400);
    if ((await driver.findElements(By.css("[role=menu]"))).length) await click(By.xpath("//*[@role='menu']//button[contains(.,'Vybrat obrázek')]"));
    await opened();
    await el(By.css("[aria-modal] button.face"), 30000);
    await wait(500);
    await shot("portret-vyrez");
  },
  async obliceje() {
    await open("Dvořákovi");
    await go("Dvořák", "Jaroslav");
    await js("window.__mediaPick = arguments[0]", [await familyPhoto()]);
    await poke(byText("+ Vložit…", "button"));
    await opened(900);
    await mb("Vložit");
    await wait(1500);
    await poke(containing(PHOTO, "button"));
    await opened(900);
    await mb("Označit obličeje");
    await el(By.css("[aria-modal] button.suggestion"), 30000);
    await wait(500);
    const faces = await driver.findElements(By.css("[aria-modal] button.suggestion"));
    await faces[Math.min(2, faces.length - 1)].click();
    await wait(500);
    await click(By.css("[aria-modal] .pick button.primary"));
    await wait(800);
    await shot("obliceje", "(//*[@aria-modal])[last()]");
  },
  async "zapis-svatba"() {
    await open("Dvořákovi");
    await go("Dvořák", "Jindřich");
    await poke(byText("upravit", "button"));
    await opened();
    await blur();
    await shot("zapis-svatba", "[aria-modal]", [{ q: "//*[@aria-modal]//button[normalize-space(.)='+ Pramen']", n: 1, pad: 4, right: true }]);
  },
};
