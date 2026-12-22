// Lidé na fotkách: zakreslení rámečku obličeje, výběr osoby a zrušení označení.
// Systémový dialog pro výběr souboru nejde ovládat, cesta se podstrčí přes window.
import { test } from "node:test";
import { mkdtempSync, writeFileSync } from "node:fs";
import zlib from "node:zlib";
import os from "node:os";
import path from "node:path";
import {
  assert,
  By,
  byText,
  click,
  containing,
  driver,
  el,
  gone,
  inModal,
  modal,
  newTreeWithPerson,
  useApp,
} from "./helpers.mjs";

useApp();

// Nejmenší platný obrázek PNG 1×1 (syntetická data); v okně se roztáhne.
const PNG = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
  "base64",
);
const dir = mkdtempSync(path.join(os.tmpdir(), "atavia-e2e-faces-"));
const photo = path.join(dir, "rodina.png");
writeFileSync(photo, PNG);

const tagger = '[aria-modal][aria-label^="Lidé na fotce"]';

/** Obrázek PNG z bodů RGBA (bez komprese filtrů, jen zlib). */
function png(w, h, rgba) {
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(zlib.crc32(body));
    return Buffer.concat([len, body, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr.set([8, 6, 0, 0, 0], 8);
  const raw = Buffer.alloc(h * (w * 4 + 1));
  for (let y = 0; y < h; y++) rgba.copy(raw, y * (w * 4 + 1) + 1, y * w * 4, (y + 1) * w * 4);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/** Kreslený obličej uprostřed (syntetická data, stejný jako v testu jádra). */
function cartoon(w, h) {
  const [cx, cy, r] = [w / 2, h / 2, 60];
  const img = Buffer.alloc(w * h * 4);
  const fill = (inside, [R, G, B]) => {
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++)
        if (inside(x + 0.5, y + 0.5)) img.set([R, G, B, 255], (y * w + x) * 4);
  };
  const ellipse = (ex, ey, rx, ry) => (x, y) => ((x - ex) / rx) ** 2 + ((y - ey) / ry) ** 2 <= 1;
  fill(() => true, [90, 110, 140]);
  fill(ellipse(cx, cy, 0.8 * r, r), [224, 180, 150]);
  const hair = ellipse(cx, cy - 0.675 * r, 0.85 * r, 0.475 * r);
  fill((x, y) => y <= cy - 0.675 * r && hair(x, y), [60, 40, 25]);
  for (const side of [-1, 1]) {
    const ex = cx + side * 0.367 * r;
    fill(ellipse(ex, cy - 0.283 * r, 0.167 * r, 0.083 * r), [255, 255, 255]);
    fill(ellipse(ex, cy - 0.283 * r, 0.083 * r, 0.067 * r), [40, 30, 20]);
    fill((x, y) => Math.abs(x - ex) <= 0.2 * r && Math.abs(y - (cy - 0.533 * r)) <= 0.025 * r, [60, 40, 30]);
  }
  fill((x, y) => {
    const t = (y - (cy - 0.167 * r)) / (0.367 * r);
    return t >= 0 && t <= 1 && Math.abs(x - cx) <= 0.117 * r * t;
  }, [200, 150, 125]);
  const mouth = ellipse(cx, cy + 0.442 * r, 0.333 * r, 0.192 * r);
  fill((x, y) => y >= cy + 0.442 * r && mouth(x, y), [150, 60, 60]);
  return png(w, h, img);
}
const face = path.join(dir, "portret.png");
writeFileSync(face, cartoon(320, 240));

test("označení obličeje na fotce a jeho zrušení", async () => {
  await newTreeWithPerson();
  await driver.executeScript("window.__mediaPick = arguments[0]", [photo]);
  await click(byText("+ Vložit…", "button"));
  await modal();
  await (await inModal(By.xpath(".//button[normalize-space(.)='Vložit']"))).click();
  await gone(By.css("[aria-modal]"));
  await click(containing("rodina", "button"));
  await modal();
  await click(byText("Označit obličeje", "button"));
  const frame = await el(By.css(`${tagger} .frame`));
  await el(containing("nikdo není označený"));
  // jednobarevný obrázek: program obličej nenavrhne
  await el(containing("žádný další obličej nenašel"));
  await driver.wait(
    async () => (await driver.executeScript("return arguments[0].getBoundingClientRect().height", frame)) > 50,
    5000,
    "obrázek se nezobrazil",
  );
  // tah myší od středu doprava dolů zakreslí rámeček
  await driver
    .actions()
    .move({ origin: frame, x: -20, y: -20 })
    .press()
    .move({ origin: frame, x: 10, y: 5 })
    .move({ origin: frame, x: 30, y: 30 })
    .release()
    .perform();
  await el(containing("Kdo to je?"));
  // jediná osoba přiřazená k fotce bez označení je předvybraná
  await click(By.css(`${tagger} .pick button.primary`));
  await el(By.css(`${tagger} .box[aria-label="Obličej: Jan Testovací"]`));
  const box = await el(By.css(`${tagger} .box`));
  const r = await driver.executeScript("const r = arguments[0].getBoundingClientRect(); return { width: r.width, height: r.height };", box);
  assert.ok(r.width > 20 && r.height > 20, `rámeček ${r.width}×${r.height}`);

  // zrušení označení křížkem, osobě fotka zůstane
  await click(By.css(`${tagger} button[aria-label="Zrušit označení"]`));
  await gone(By.css(`${tagger} .box`));
  await el(containing("bez označení"));
  await click(By.css(`${tagger} header button.close`));
  await gone(By.css(tagger));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});

test("program navrhne obličej a po potvrzení ho označí", async () => {
  await driver.executeScript("window.__mediaPick = arguments[0]", [face]);
  await click(byText("+ Vložit…", "button"));
  await modal();
  await (await inModal(By.xpath(".//button[normalize-space(.)='Vložit']"))).click();
  await gone(By.css("[aria-modal]"));
  await click(containing("portret", "button"));
  await modal();
  await click(byText("Označit obličeje", "button"));
  await el(containing("navrhl 1 obličej"), 30000);
  // fotka má svůj poměr stran (320 × 240), není roztažená do čtverce
  const shape = await driver.executeScript(
    "const r = document.querySelector(arguments[0]).getBoundingClientRect(); return r.width / r.height;",
    `${tagger} .frame img`,
  );
  assert.ok(Math.abs(shape - 4 / 3) < 0.02, `poměr stran ${shape}`);
  // návrh nic neoznačí, dokud ho uživatel nepotvrdí
  await el(containing("nikdo není označený"));
  const suggestion = await el(By.css(`${tagger} button.suggestion`));
  const r = await driver.executeScript(
    "const f = arguments[0].parentElement.getBoundingClientRect(), r = arguments[0].getBoundingClientRect(); return [(r.left + r.width / 2 - f.left) / f.width, (r.top + r.height / 2 - f.top) / f.height];",
    suggestion,
  );
  assert.ok(Math.abs(r[0] - 0.5) < 0.06 && Math.abs(r[1] - 0.5) < 0.1, `střed návrhu ${r}`);
  await suggestion.click();
  await el(containing("Kdo to je?"));
  await click(By.css(`${tagger} .pick button.primary`));
  await el(By.css(`${tagger} .box[aria-label="Obličej: Jan Testovací"]`));
  await gone(By.css(`${tagger} button.suggestion`));
  await click(By.css(`${tagger} header button.close`));
  await gone(By.css(tagger));
  await (await inModal(byText("Zavřít", "button"))).click();
  await gone(By.css("[aria-modal]"));
});
