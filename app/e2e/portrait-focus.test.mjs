// Portrét na výšku míří na obličej: na kartě i v kruhu ve stromu, i po Zpět a Znovu.
import { test } from "node:test";
import { mkdtempSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { drawFaces } from "./drawFaces.mjs";
import { assert, By, byText, click, driver, el, gone, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-focus-"));
const button = By.css("section.person .portrait-button");
const item = (label) => By.xpath(`//div[@role='menu']//button[normalize-space(.)='${label}']`);

/** V jaké výšce fotky (0–1) je střed rámečku portrétu na kartě; null, dokud je vidět celá šířka shora. */
const cardCenter = () =>
  driver.executeScript(`
    const img = document.querySelector("section.person .portrait img");
    if (!img) return null;
    const i = img.getBoundingClientRect(), f = img.closest(".portrait").getBoundingClientRect();
    return i.height > f.height * 1.5 ? (f.top + f.height / 2 - i.top) / i.height : null;`);
const aims = (y, tolerance, message) =>
  driver.wait(async () => { const c = await cardCenter(); return c !== null && Math.abs(c - y) < tolerance; }, 20000, message);

async function usePhoto(file, first) {
  await driver.executeScript("window.__mediaPick = arguments[0]", [file]);
  await click(button);
  await click(item(first ? "Vybrat obrázek…" : "Změnit…"));
  await click(byText("Použít celou fotku", "button"));
  await gone(By.css("[aria-modal]"));
}

test("celá fotka na výšku se natočí na obličej", async () => {
  await newTreeWithPerson();
  const photo = path.join(dir, "vysoka.png");
  await drawFaces(photo, 400, 1000, [{ cx: 200, cy: 650, r: 180, from: 0, width: 400, bg: "#5a6e8c" }]);
  await usePhoto(photo, true);
  // střed hlavy je asi v 62 % výšky
  await aims(0.62, 0.05, "portrét na kartě nemíří na obličej");
});

test("kruh ve stromu má obličej uprostřed", async () => {
  await click(byText("Strom", "button"));
  await el(By.css(".tree svg image"));
  const at = await driver.executeScript(`
    const image = document.querySelector(".tree svg image"), circle = image.parentNode.querySelector("clipPath circle");
    const n = (e, a) => Number(e.getAttribute(a));
    return { face: n(image, "y") + 0.62 * n(image, "height"), center: n(circle, "cy"), ratio: n(image, "height") / n(image, "width") };`);
  assert.ok(Math.abs(at.ratio - 2.5) < 0.01 && Math.abs(at.face - at.center) < 5, JSON.stringify(at));
  await click(byText("Karta osoby", "button"));
  await el(button);
});

test("fotka bez obličeje míří do horní třetiny a Zpět vrátí původní", async () => {
  const photo = path.join(dir, "bez-obliceje.png");
  await drawFaces(photo, 400, 1000, []);
  await usePhoto(photo, false);
  await aims(1 / 3, 0.01, "portrét nemíří do horní třetiny");
  await click(By.css('button[title^="Zpět:"]'));
  await aims(0.62, 0.05, "Zpět nevrátilo umístění");
});
