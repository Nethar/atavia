// Portrét osoby: nápis při najetí myší, výřez z fotky s více lidmi, celá fotka a nový výřez.
// Fotka je nakreslená v okně programu (syntetická data), cesta se podstrčí přes window.
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { assert, By, byText, click, containing, driver, el, gone, newTreeWithPerson, useApp } from "./helpers.mjs";

useApp({ inlineCard: true });

const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-crop-"));
const photo = path.join(dir, "rodina.png");
const portraitImg = By.css('section.person .portrait img[src*="media"]');
const button = By.css("section.person .portrait-button");
const item = (label) => By.xpath(`//div[@role='menu']//button[normalize-space(.)='${label}']`);

/** Dva kreslené obličeje vedle sebe, vlevo na červeném a vpravo na modrém pozadí. */
async function drawPhoto() {
  const data = await driver.executeScript(`
    const c = document.createElement("canvas");
    c.width = 800; c.height = 400;
    const g = c.getContext("2d");
    const oval = (x, y, rx, ry, color, from = 0, to = 7) => {
      g.fillStyle = color; g.beginPath(); g.ellipse(x, y, rx, ry, 0, from, Math.min(to, Math.PI * 2)); g.fill();
    };
    [[200, "#8c5a5a", 80], [600, "#5a6e8c", 100]].forEach(([cx, bg, r]) => {
      const cy = 200;
      g.fillStyle = bg; g.fillRect(cx - 200, 0, 400, 400);
      oval(cx, cy, 0.8 * r, r, "#e0b496");
      oval(cx, cy - 0.675 * r, 0.85 * r, 0.475 * r, "#3c2819", Math.PI, Math.PI * 2);
      for (const s of [-1, 1]) {
        const ex = cx + s * 0.367 * r;
        oval(ex, cy - 0.283 * r, 0.167 * r, 0.083 * r, "#fff");
        oval(ex, cy - 0.283 * r, 0.083 * r, 0.067 * r, "#281e14");
        g.fillStyle = "#3c281e"; g.fillRect(ex - 0.2 * r, cy - 0.558 * r, 0.4 * r, 0.05 * r);
      }
      g.fillStyle = "#c8967d"; g.beginPath(); g.moveTo(cx, cy - 0.167 * r);
      g.lineTo(cx + 0.117 * r, cy + 0.2 * r); g.lineTo(cx - 0.117 * r, cy + 0.2 * r); g.fill();
      oval(cx, cy + 0.442 * r, 0.333 * r, 0.192 * r, "#963c3c", 0, Math.PI);
    });
    return c.toDataURL("image/png").split(",")[1];`);
  writeFileSync(photo, Buffer.from(data, "base64"));
}

/** Rozměry portrétu a barva v jeho levém horním rohu. */
const portraitInfo = () =>
  driver.executeAsyncScript(`
    const done = arguments[arguments.length - 1];
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      const c = document.createElement("canvas");
      c.width = img.naturalWidth; c.height = img.naturalHeight;
      const g = c.getContext("2d");
      g.drawImage(img, 0, 0);
      done({ w: c.width, h: c.height, corner: [...g.getImageData(3, 3, 1, 1).data] });
    };
    img.onerror = () => done(null);
    img.src = document.querySelector('section.person .portrait img').src;`);

const cropBox = () =>
  driver.executeScript(`
    const s = document.querySelector(".stage").getBoundingClientRect(), r = document.querySelector(".crop").getBoundingClientRect();
    return { x: (r.left - s.left) / s.width, y: (r.top - s.top) / s.height, w: r.width / s.width, h: r.height / s.height, ratio: r.width / r.height };`);

test("při najetí myší portrét ukáže, že jde změnit", async () => {
  await newTreeWithPerson();
  // nápis je zatím průhledný, el() čeká na viditelný prvek
  await el(button);
  const overlay = await driver.findElement(By.css("section.person .portrait .overlay"));
  const opacity = () => driver.executeScript("return Number(getComputedStyle(arguments[0]).opacity)", overlay);
  await driver.actions().move({ origin: await el(By.css("h1")) }).perform();
  await driver.wait(async () => (await opacity()) === 0, 3000, "nápis je vidět i bez myši");
  assert.match(await driver.executeScript("return arguments[0].textContent", overlay), /Přidat fotku/);
  await driver.actions().move({ origin: await el(button) }).perform();
  await driver.wait(async () => (await opacity()) === 1, 3000, "nápis se neukázal");
});

test("výřez z fotky s více lidmi", async () => {
  await drawPhoto();
  await driver.executeScript("window.__mediaPick = arguments[0]", [photo]);
  await click(button);
  await click(item("Vybrat obrázek…"));
  await el(containing("Fotka pro portrét", "h2"));
  // rámeček se sám nastaví na větší obličej (vpravo) a má poměr stran portrétu
  await driver.wait(
    async () => {
      const b = await cropBox().catch(() => null);
      return b && b.w < 0.4 && Math.abs(b.x + b.w / 2 - 0.75) < 0.04;
    },
    30000,
    "rámeček není na větším obličeji",
  );
  assert.ok(Math.abs((await cropBox()).ratio - 0.8) < 0.02);
  // druhý obličej se vybere kliknutím na jeho rámeček
  await click(By.css(".stage button.face:not(.inside)"));
  await driver.wait(async () => Math.abs((await cropBox()).x + (await cropBox()).w / 2 - 0.25) < 0.04, 5000);
  // tažením za roh se rámeček zmenší, protější roh zůstane na místě
  const before = await cropBox();
  await driver
    .actions()
    .move({ origin: await el(By.css(".crop .se")) })
    .press()
    .move({ origin: await el(By.css(".crop .se")), x: -30, y: -30 })
    .release()
    .perform();
  const after = await cropBox();
  assert.ok(after.w < before.w - 0.01 && Math.abs(after.x - before.x) < 0.01, `${JSON.stringify(before)} → ${JSON.stringify(after)}`);
  assert.ok(Math.abs(after.ratio - 0.8) < 0.02);
  // tažením uvnitř se posune
  await driver
    .actions()
    .move({ origin: await el(By.css(".crop")) })
    .press()
    .move({ origin: await el(By.css(".crop")), x: 0, y: 15 })
    .release()
    .perform();
  const moved = await cropBox();
  assert.ok(moved.y > after.y + 0.01 && Math.abs(moved.w - after.w) < 0.01, "rámeček se neposunul");

  await click(byText("Použít výřez", "button"));
  await gone(By.css("[aria-modal]"));
  await el(portraitImg);
  const info = await portraitInfo();
  assert.ok(info && info.w < 400 && Math.abs(info.w / info.h - 0.8) < 0.02, JSON.stringify(info));
  assert.ok(info.corner[0] > info.corner[2] + 20, `výřez není z levé poloviny: ${info.corner}`);
  // celá fotka se do rodokmenu nevložila
  await el(containing("Zatím žádné fotky ani dokumenty"));
});

test("celá fotka, nový výřez z ní a Zpět", async () => {
  await driver.executeScript("window.__mediaPick = arguments[0]", [photo]);
  await click(button);
  await click(item("Změnit…"));
  await click(byText("Použít celou fotku", "button"));
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => (await portraitInfo())?.w === 800, 5000, "portrétem není celá fotka");

  await click(button);
  await click(item("Udělat výřez…"));
  await el(By.css(".crop"));
  // celá fotka už portrétem je, nabízí se jen výřez
  assert.equal((await driver.findElements(byText("Použít celou fotku", "button"))).length, 0);
  await click(byText("Použít výřez", "button"));
  await gone(By.css("[aria-modal]"));
  await driver.wait(async () => (await portraitInfo())?.w < 400, 5000, "výřez se nepoužil");
  await click(By.css('button[title^="Zpět:"]'));
  await driver.wait(async () => (await portraitInfo())?.w === 800, 5000, "Zpět nevrátilo celou fotku");
});
