// Kopírování stromu a vějíře do schránky jako obrázek: celý, nebo jen označený výřez.
import { after, test } from "node:test";
import { assert, By, byText, click, containing, driver, editLayout, el, gone, inModal, Key, modal, newTreeWithPerson, settled, useApp } from "./helpers.mjs";

after(async () => {
  await driver?.executeScript("localStorage.removeItem('treeLook')").catch(() => {});
});

useApp();

/** Pravé tlačítko na prázdném místě plochy (vlevo nahoře) a výběr položky. */
async function backgroundMenu(label) {
  await driver.executeScript(`const svg = document.querySelector(".canvas > svg, svg[data-ready]"), r = svg.getBoundingClientRect();
    svg.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2, clientX: r.left + 8, clientY: r.top + 8 }));`);
  await click(byText(label, "button"));
}

/** Obrázek předaný schránce: rozměry a podíl bílých bodů. */
async function copied() {
  await el(containing("Obrázek je ve schránce, můžete ho vložit"));
  await driver.wait(() => driver.executeScript("return window.__copied"), 5000, "obrázek se nezkopíroval");
  const image = await driver.executeScript("const c = window.__copied; window.__copied = null; return c");
  assert.deepEqual(image.corner, [255, 255, 255, 255], "pozadí má být bílé");
  return image;
}

/** Posun myši po ploše v bodech od jejího levého horního rohu. */
const pointer = async (...steps) => {
  const r = await driver.executeScript("const r = document.querySelector('[data-tree-crop]').getBoundingClientRect(); return { x: r.left, y: r.top }");
  let a = driver.actions();
  for (const s of steps) a = s === "down" ? a.press() : s === "up" ? a.release() : a.move({ x: Math.round(r.x + s[0]), y: Math.round(r.y + s[1]) });
  await a.perform();
};
const crop = By.css("[data-tree-crop]");

test("strom, výřez i vějíř se zkopírují jako obrázek", async () => {
  await newTreeWithPerson();
  await click(byText("+ Přidat otce", "button"));
  await modal();
  await (await inModal(By.css('input[placeholder="Jméno"]'))).sendKeys("Josef");
  await (await inModal(byText("Přidat", "button"))).click();
  await gone(By.css("[aria-modal]"));
  await driver.executeScript(`const write = navigator.clipboard.write.bind(navigator.clipboard);
    navigator.clipboard.write = async (items) => {
      const bitmap = await createImageBitmap(await items[0].getType("image/png"));
      const c = document.createElement("canvas");
      c.width = bitmap.width;
      c.height = bitmap.height;
      const g = c.getContext("2d");
      g.drawImage(bitmap, 0, 0);
      const data = g.getImageData(0, 0, c.width, c.height).data;
      let ink = 0;
      for (let i = 0; i < data.length; i += 4) if (data[i] < 200) ink++;
      window.__copied = { w: c.width, h: c.height, ink, corner: [...data.slice(0, 4)] };
      return write(items);
    };`);
  await click(By.css("[data-view=tree]"));
  await el(By.css(".canvas > svg .node"));
  await settled();

  await backgroundMenu("Kopírovat celý strom");
  const whole = await copied();
  assert.ok(whole.ink > 1000, `obrázek je prázdný: ${JSON.stringify(whole)}`);

  // na přiblížení nezáleží
  await click(By.css('.canvas button[title*="řiblížit"], .canvas button[title*="většit"]'));
  await backgroundMenu("Kopírovat celý strom");
  assert.deepEqual(await copied(), whole);

  // Esc výřez zruší a nic nezkopíruje
  await backgroundMenu("Kopírovat výřez…");
  await el(crop);
  await driver.actions().sendKeys(Key.ESCAPE).perform();
  await gone(crop);
  assert.equal(await driver.executeScript("return window.__copied"), null);

  // tažením: poměr stran obrázku odpovídá označenému místu
  await backgroundMenu("Kopírovat výřez…");
  await el(crop);
  await pointer([20, 20], "down", [200, 90], [420, 220], "up");
  await gone(crop);
  const dragged = await copied();
  assert.ok(Math.abs(dragged.w / dragged.h - 2) < 0.05, JSON.stringify(dragged));

  // dvěma kliknutími, i odspodu nahoru
  await backgroundMenu("Kopírovat výřez…");
  await el(crop);
  await pointer([420, 220], "down", "up");
  await el(containing("Teď protilehlý roh"));
  await pointer([20, 20], "down", "up");
  await gone(crop);
  assert.deepEqual(await copied(), dragged);

  // upravený strom (Moje stromy)
  await editLayout();
  await el(By.css("svg[data-ready]"));
  await backgroundMenu("Kopírovat celý strom");
  assert.ok((await copied()).ink > 1000);
  await backgroundMenu("Kopírovat výřez…");
  await el(crop);
  await pointer([20, 60], "down", [620, 360], "up");
  await gone(crop);
  const view = await copied();
  assert.ok(Math.abs(view.w / view.h - 2) < 0.05, JSON.stringify(view));
  await click(byText("Hotovo", "button"));

  await click(byText("Vějíř", "button"));
  await el(By.css("svg g.segment"));
  await settled();
  await backgroundMenu("Kopírovat celý vějíř");
  assert.ok((await copied()).ink > 1000);
});
