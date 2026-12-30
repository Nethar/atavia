// Tvar portrétu v boxech (⚙ Nastavení › Tvar portrétu): bez výběru se řídí umístěním, vybraný
// platí nad jménem i vedle jména a stejně vyjde i v obrázku pro tisk a export.
import { after, test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { drawFaces } from "./drawFaces.mjs";
import { assert, By, byText, click, driver, el, gone, newTreeWithPerson, useApp } from "./helpers.mjs";

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-shape-"));
after(async () => {
  await driver?.executeScript("for (const k of ['treeLook', 'treeBox', 'treeSettingsOpen']) localStorage.removeItem(k)").catch(() => {});
});

useApp({ inlineCard: true });

/** Výřez portrétu ve stromu: [značka, šířka, výška]. */
const clip = () =>
  driver.executeScript(`
    const c = document.querySelector(".tree svg g.node clipPath")?.firstElementChild;
    if (!c) return null;
    const n = (a) => Number(c.getAttribute(a));
    return c.tagName === "circle" ? ["circle", 2 * n("r"), 2 * n("r")] : ["rect", n("width"), n("height")];`);
const drawn = async (want) =>
  driver.wait(async () => JSON.stringify(await clip()) === JSON.stringify(want), 10000).catch(async () => assert.deepEqual(await clip(), want));
const shape = By.css("aside.tree-settings select[data-option='portrait-shape']");
const shown = async () => (await el(shape)).getAttribute("value");
const pick = async (v) =>
  driver.executeScript("arguments[0].value = arguments[1]; arguments[0].dispatchEvent(new Event('change', { bubbles: true }))", await el(shape), v);
const toggleTop = () => click(By.css("aside.tree-settings [data-option='portrait-top']"));
/** Strom jako obrázek (stejná cesta jako tisk a export): PNG v base64. */
async function printed() {
  await driver.executeScript(`window.__png = null;
    navigator.clipboard.write = async (items) => {
      const bytes = new Uint8Array(await (await items[0].getType("image/png")).arrayBuffer());
      window.__png = btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""));
    };
    const svg = document.querySelector(".canvas > svg"), r = svg.getBoundingClientRect();
    svg.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: r.left + 8, clientY: r.top + 8 }));`);
  await click(byText("Kopírovat celý strom", "button"));
  const png = await driver.wait(() => driver.executeScript("return window.__png"), 10000, "obrázek se nevytvořil");
  if (process.env.SHAPE_OUT) writeFileSync(path.join(process.env.SHAPE_OUT, `${await savedShape()}-${(await clip())[2]}.png`), png, "base64");
  return png;
}
const savedShape = () => driver.executeScript("return JSON.parse(localStorage.getItem('treeBox') ?? '{}').portraitShape ?? null");

test("tvar portrétu: podle umístění, vybraný pro obě umístění", async () => {
  await driver.executeScript("for (const k of ['treeLook', 'treeBox']) localStorage.removeItem(k)");
  await driver.navigate().refresh();
  await newTreeWithPerson();
  const photo = path.join(dir, "foto.png");
  await drawFaces(photo, 400, 500, [{ cx: 200, cy: 250, r: 130, from: 0, width: 400, bg: "#5a6e8c" }]);
  await driver.executeScript("window.__mediaPick = arguments[0]", [photo]);
  await click(By.css("section.person .portrait-button"));
  await click(By.xpath("//div[@role='menu']//button[normalize-space(.)='Vybrat obrázek…']"));
  await click(byText("Použít celou fotku", "button"));
  await gone(By.css("[aria-modal]"));
  await click(By.css("[data-view=tree]"));
  await click(byText("Příbuzenstvo", "button"));
  if (!(await driver.findElements(By.css("aside.tree-settings"))).length) await click(By.css("[data-tree-settings]"));

  // bez výběru jako dřív: vedle jména kulatý, nad jménem hranatý
  await drawn(["circle", 40, 40]);
  assert.equal(await shown(), "round");
  const beside = await printed();
  await toggleTop();
  await drawn(["rect", 48, 58]);
  assert.equal(await shown(), "square");
  assert.equal(await savedShape(), null);

  // kulatý platí nad jménem i vedle něj
  await pick("round");
  await drawn(["circle", 58, 58]);
  const roundTop = await printed();
  await toggleTop();
  await drawn(["circle", 40, 40]);
  assert.equal(await savedShape(), "round");
  assert.ok((await printed()) === beside, "výběr dosavadního tvaru obrázek nemění");

  // hranatý také, vedle jména se stejnými poměry jako nad ním
  await pick("square");
  await drawn(["rect", 40, 48]);
  assert.ok((await printed()) !== beside, "hranatý portrét je v obrázku jiný než kulatý");
  await toggleTop();
  await drawn(["rect", 48, 58]);
  assert.equal(await savedShape(), "square");
  assert.ok((await printed()) !== roundTop, "hranatý portrét nad jménem je v obrázku jiný než kulatý");
});
