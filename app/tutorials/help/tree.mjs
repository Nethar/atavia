// Strom: druhy stromů, panel Nastavení, vějíř, Moje stromy.
import { ancestorsTree, By, byText, cardMore, click, driver, el, Key } from "../../e2e/helpers.mjs";
import { blur, esc, fit, generations, go, js, keys, load, opened, panel, shot, tab, wait } from "./kit.mjs";
import { addTree } from "./trees.mjs";

addTree("Boxy", `
I1 Bořivoj /Šťastný/ | SEX M | BIRT = 12 MAR 1885, Žďár nad Sázavou
I2 Jan /Novák/ | SEX M | TITL Ing. | BIRT = 12 MAR 1901, Brno | DEAT = 5 NOV 1975, Praha | OCCU kovář
`);

/** Otevře rodokmen, osobu a strom; `look` je nastavení stromu. */
async function show(tree, surname, given, look = {}, more = {}) {
  await load(tree === "Rozrostlí" || tree === "Vějíř" ? "Dvořákovi" : tree, { tree, settings: { treeLook: look, ...more } });
  await go(surname, given);
  await tab();
}
const NODE = "//*[local-name()='g'][contains(@class,'node')]";
/** Spustí kliknutí na box s daným jménem. */
async function clickNode(given, where = ".tree") {
  const at = await js(
    `const g = [...document.querySelectorAll(arguments[1] + " g")].filter((n) => n.textContent.includes(arguments[0]) && n.querySelector("rect")).sort((a, b) => a.textContent.length - b.textContent.length)[0];
     const r = g.querySelector("rect").getBoundingClientRect(); return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) }`,
    given,
    where,
  );
  await driver.actions().move({ ...at, origin: "viewport" }).press().release().perform();
  await wait(700);
}
const options = (name) => js("return [...document.querySelector(`[data-option=${arguments[0]}]`).options].map((o) => [o.value, o.text])", name);
const choose = (name, value) =>
  js("const e = document.querySelector(`[data-option=${arguments[0]}]`); e.value = arguments[1]; e.dispatchEvent(new Event('change', { bubbles: true }))", name, value);

export default {
  async "strom-vyvod"() {
    await show("Dvořákovi", "Dvořák", "Jindřich", { mode: "relatives" });
    await generations(4);
    await panel(true);
    await fit();
    await shot("strom-vyvod", ".right", [
      { q: ".tree .toolbar .seg", n: 1 },
      { q: "button[data-mode='ancestors']", n: 2 },
      { q: ".tree .toolbar .gens", all: true, n: 3 },
      { q: "[data-option=evidence]", n: 4 },
      { q: "[data-tree-settings]", n: 5 },
      { q: "[data-tree-find-open]", n: 6 },
      { q: "[data-tree-print]", n: 7 },
      { q: "button.my-trees", n: 8, right: true },
      { q: ".zoom", n: 9 },
      { q: "aside.tree-settings", pad: 0 },
    ]);
    const head = (t) => `//aside//h3[normalize-space(.)='${t}']`;
    const row = (k) => `//aside//*[@data-option='${k}']/..`;
    await shot("strom-nastaveni", ".right", [
      { q: [head("Kdo ve stromu je"), "//aside//label[contains(.,'Sourozenci')]", row("other-children")], all: true, n: 1, right: true },
      { q: [head("Co je v boxech"), row("content"), row("box-photo"), row("portrait-shape"), "[data-edit-content]"], all: true, n: 2, right: true },
      { q: [head("Rozložení"), row("direction"), row("ancestry")], all: true, n: 3, right: true },
      { q: [head("Vzhled"), row("font"), row("box-width"), row("panel-alt-gen"), row("panel-young-dead")], all: true, n: 4, right: true },
    ]);
  },
  async "strom-odsud"() {
    await show("Rozrostlí", "Dvořák", "Petr", { mode: "relatives" });
    await generations(2);
    await panel(false);
    await fit();
    await clickNode("Věra");
    await shot("strom-odsud", ["g.node", "//button[normalize-space(.)='Strom odsud']"], [], 30);
  },
  async "strom-pridat"() {
    await show("Dvořákovi", "Horák", "Věra", { mode: "family" });
    await panel(false);
    await fit();
    // „+“ u boxu, jako když je nad ním myš
    await js("[...document.querySelectorAll('.tree g.node:not(.root)')].find((n) => n.textContent.includes('Jaroslav')).dispatchEvent(new PointerEvent('pointerenter'))");
    await wait(400);
    await shot("strom-pridat", ["g.node", "g.add"], [
      { q: "g.add[data-add='parent']", n: 1, pad: 6 },
      { q: ["g.add[data-add='partner']", "g.add[data-add='child']"], all: true, n: 2, pad: 6, right: true },
      { q: ["g.add[data-hover-add]", `${NODE}[not(contains(@class,'root'))][contains(.,'Jaroslav')]`], all: true, n: 3, pad: 6, right: true },
    ], 30);
  },
  async "strom-partner-pod"() {
    await show("Rodovi", "Rodový", "Jan", { mode: "descendants", partnerBelow: true });
    await panel(false);
    await fit();
    await shot("strom-partner-pod", "g.node", [], 30);
  },
  async "strom-sirsi-rodina"() {
    await show("Sirsi", "Dvořák", "Jindřich", { mode: "family", wideFamily: true, orientation: "horizontal" });
    await panel(false);
    await fit();
    await shot("strom-sirsi-rodina", "g.node", [], 12);
  },
  async "strom-svazky"() {
    await show("Svazky", "Marek", "Josef", { mode: "descendants" });
    await panel(false);
    await fit();
    await shot("strom-svazky", "g.node", [], 24);
  },
  async "strom-prazdna-mista"() {
    await show("Dvořákovi", "Dvořák", "Petr", { mode: "ancestors", blanks: true, orientation: "horizontal" });
    await generations(4);
    await panel(false);
    await fit();
    await shot("strom-prazdna-mista", ["g.node", "g.blank"], [], 10);
  },
  async "o-generaci-dolu"() {
    await show("Dvořákovi", "Dvořák", "Petr", { mode: "ancestors" });
    await click(By.css("[data-view=card]"));
    await cardMore("Nastavit jako domovskou osobu");
    await go("Dvořák", "Jindřich");
    await tab();
    await panel(false);
    await fit();
    await click(By.css("[data-step-down] .others"));
    await wait(500);
    await shot("o-generaci-dolu", ["g.node", "[data-step-down]", "[role=menu]"], [], 30);
    await esc();
  },
  async "strom-dolozene"() {
    await show("Rozrostlí", "Dvořák", "Jaroslav", { mode: "ancestors", evidenceModes: ["ancestors"], evidenceExtras: ["residence", "occupation"] });
    await generations(3);
    await panel(true);
    await fit();
    await shot("strom-dolozene", ".right");
  },
  async zobrazeni() {
    await show("Dvořákovi", "Dvořák", "Jindřich", { mode: "relatives" });
    await generations(4);
    await panel(false);
    await click(By.css("button.my-trees"));
    await wait(400);
    await click(By.xpath("//*[self::button][contains(.,'Upravit rozložení')]"));
    await el(By.css(".views svg[data-ready]"), 20000);
    await wait(900);
    await clickNode("Jindřich", ".views");
    await el(By.css(".float-bar"));
    await shot("zobrazeni", ".right", [
      { q: ".views button.my-trees", n: 1 },
      { q: ["//button[normalize-space(.)='+ Osoba…']", "//button[normalize-space(.)='+ Komentář…']"], all: true, n: 2 },
      { q: ".float-bar", n: 3 },
      { q: "//div[contains(@class,'toolbar')]//button[normalize-space(.)='Znovu rozmístit']", n: 4 },
      { q: ".views .toolbar button.primary", n: 5, right: true },
    ]);
  },
  async "vzhled-boxu"() {
    await show("Dvořákovi", "Dvořák", "Jindřich", { mode: "relatives" });
    await panel(true);
    await click(By.css("[data-edit-content]"));
    await opened();
    await shot("vzhled-boxu");
  },
  async boxy() {
    // box bez označení: rámeček a tlačítka + by ukázku rušily
    const plain = () => js("document.querySelectorAll('g.node').forEach((n) => n.classList.remove('selected', 'root')); document.querySelectorAll('g.add, g.toggle').forEach((b) => (b.style.display = 'none'))");
    await show("Boxy", "Šťastný", "Bořivoj", { mode: "family" }, { treeBox: { lines: [{ text: "{jméno} {příjmení}", bold: true }, { text: "* {narození} {místo narození}" }], photo: "none", auto: true } });
    await panel(true);
    await fit();
    for (const [i, [value, name]] of (await options("font")).entries()) {
      await choose("font", value);
      await wait(700);
      await plain();
      await shot(`box-pisma.${i + 1}`, "g.node", [], 6, name);
    }
    await show("Boxy", "Novák", "Jan", { mode: "family" });
    await panel(true);
    await fit();
    for (const [i, [value, name]] of (await options("content")).filter(([v]) => v !== "own").entries()) {
      await choose("content", value);
      await wait(700);
      await plain();
      await shot(`box-sablony.${i + 1}`, "g.node", [], 6, name);
    }
  },
  async vejir() {
    await show("Vějíř", "Dvořák", "Petr", { mode: "fan" });
    await generations(6);
    await panel(false);
    await fit();
    await shot("vejir", ".fan");
    await click(By.css("[data-tree-find-open]"));
    await (await el(By.css("[data-tree-find] input"))).sendKeys("horák");
    await wait(600);
    await shot("vejir-hledani", ".fan");
    await esc();
  },
  async "vejir-pokryti"() {
    await show("Vějíř", "Dvořák", "Petr", { mode: "fan" }, { fanLook: { coverage: true } });
    await generations(8);
    await panel(false);
    await fit();
    const at = await js("const r = document.querySelector('.fan svg').getBoundingClientRect(); return { x: Math.round(r.x + r.width * 0.62), y: Math.round(r.y + r.height * 0.42) }");
    await driver.actions().move({ ...at, origin: "viewport" }).perform();
    await wait(700);
    await shot("vejir-pokryti", ".fan");
  },
};
