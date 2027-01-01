import { test } from "node:test";
import assert from "node:assert/strict";
import { previewScale, printGeometry, textPt } from "./geometry.ts";

const base = { mode: "fit", paper: "A4", orientation: "auto", margin: 10, scale: 1 };
const near = (a, b) => assert.ok(Math.abs(a - b) < 0.01, `${a} ≠ ${b}`);

test("na jednu stránku se strom vejde mezi okraje a je uprostřed", () => {
  const g = printGeometry(4000, 1000, base);
  assert.deepEqual([g.width, g.height, g.landscape], [297, 210, true]);
  near(g.content.w, 277);
  near(g.content.x, 10);
  near(g.content.y * 2 + g.content.h, 210);
});

test("více stránek: počet listů, celková velikost a strom uprostřed", () => {
  // 1000 mm × 250 mm, na listu A4 na šířku zbývá 277 × 185 mm
  const g = printGeometry((1000 * 96) / 25.4, (250 * 96) / 25.4, { ...base, mode: "tiled" });
  assert.deepEqual([g.cols, g.rows, g.sheet.w, g.sheet.h], [4, 2, 297, 210]);
  near(g.width, 4 * 277 + 20);
  // dva listy na šířku bez okrajů mezi nimi; dole zbývá místo na číslo stránky
  near(g.height, 2 * 190 - 14 * (25.4 / 72) + 20);
  near(g.content.x * 2 + g.content.w, g.width);
  // širší okraj nechá na listu míň místa, listů proto přibude
  assert.ok(printGeometry((1000 * 96) / 25.4, (250 * 96) / 25.4, { ...base, mode: "tiled", margin: 40 }).cols > g.cols);
});

test("plakát má velikost stromu s okraji, nejvýš však 5 m", () => {
  const g = printGeometry(960, 480, { ...base, mode: "poster", scale: 2 });
  near(g.width, 2 * 254 + 20);
  near(g.height, 2 * 127 + 20);
  const huge = printGeometry(400_000, 1000, { ...base, mode: "poster" });
  near(huge.width, 5080);
  assert.ok(huge.scale < 0.1);
});

test("velký okraj nechá na strom místo", () => {
  const g = printGeometry(800, 600, { ...base, paper: "A5", margin: 500 });
  assert.ok(g.content.w > 0 && g.content.h > 0);
});

test("písmo a velikost obrázku náhledu", () => {
  near(textPt(12, 1), 9);
  assert.equal(previewScale(20, 20, 2), 4);
  for (const [w, h] of [[60_000, 1500], [30_000, 30_000], [800, 600]]) {
    const s = previewScale(w, h, 2);
    assert.ok(w * s <= 1720.1 && h * s <= 1120.1, `${w} × ${h}`);
  }
});
