// Pohled po přidání generací a počítadlo generací.
import { test } from "node:test";
import assert from "node:assert/strict";
import { NORMAL, openingView, revealView, READABLE } from "./camera.ts";
import { ALL_GENERATIONS, generationRange } from "./generations.ts";

const keep = { x: 0, y: 0, w: 176, h: 66 };
const on = (v, r) => [r.x * v.scale + v.tx, r.y * v.scale + v.ty, (r.x + r.w) * v.scale + v.tx, (r.y + r.h) * v.scale + v.ty];

test("viditelné osoby pohled nezmění", () => {
  const view = { tx: 400, ty: 400, scale: 1 };
  assert.deepEqual(revealView(view, 1, { x: 0, y: -130, w: 176, h: 66 }, keep, 1000, 800), view);
});

test("osoby za okrajem se posunem a oddálením ukážou", () => {
  const added = { x: -300, y: -1040, w: 700, h: 66 };
  const v = revealView({ tx: 400, ty: 400, scale: 1 }, 1, added, keep, 1000, 800);
  assert.ok(v.scale < 1 && v.scale > READABLE);
  for (const r of [added, keep]) {
    const [x1, y1, x2, y2] = on(v, r);
    assert.ok(x1 >= 0 && y1 >= 0 && x2 <= 1000 && y2 <= 800, JSON.stringify([x1, y1, x2, y2]));
  }
});

test("široký strom se oddálí jen na čitelnou velikost a osoba zůstane vidět", () => {
  const v = revealView({ tx: 400, ty: 400, scale: 0.9 }, 0.9, { x: -20000, y: -900, w: 40000, h: 66 }, keep, 1000, 800);
  assert.equal(v.scale, READABLE);
  const [x1, , x2] = on(v, keep);
  assert.ok(x1 >= 0 && x2 <= 1000);
});

test("kvůli generacím se strom oddálí i pod čitelnou velikost", () => {
  const added = { x: -20000, y: -1430, w: 40000, h: 66 };
  const v = revealView({ tx: 400, ty: 300, scale: 0.9 }, 0.9, added, keep, 700, 540);
  assert.ok(v.scale < READABLE);
  for (const r of [added, keep]) {
    const [, y1, , y2] = on(v, r);
    assert.ok(y1 >= 0 && y2 <= 540);
  }
});

test("oddálený pohled se nepřiblíží", () => {
  assert.equal(revealView({ tx: 0, ty: 0, scale: 0.2 }, 0.2, { x: 0, y: -130, w: 176, h: 66 }, keep, 1000, 800).scale, 0.2);
});

const room = { left: 0, right: 0, top: 40, bottom: 36 };
const inside = (v, b, w, h) => {
  const [x1, y1, x2, y2] = on(v, { x: b.minX, y: b.minY, w: b.width, h: b.height });
  return x1 >= 0 && y1 >= room.top && x2 <= w && y2 <= h - room.bottom;
};

test("po otevření je vidět celý strom, malý strom v běžné velikosti", () => {
  const small = { minX: 0, minY: -130, width: 400, height: 200 };
  const s = openingView(small, keep, 1000, 800, room, 60);
  assert.equal(s.scale, NORMAL);
  assert.ok(inside(s, small, 1000, 800));
  const wide = { minX: -1200, minY: -520, width: 2400, height: 590 };
  const w = openingView(wide, keep, 1000, 800, room, 60);
  assert.ok(w.scale < NORMAL && inside(w, wide, 1000, 800));
});

test("z velkého stromu předků je hlavní osoba dole a plochu zaplní předci", () => {
  const b = { minX: -10000, minY: -3000, width: 20000, height: 3066 };
  const v = openingView(b, keep, 1000, 800, room, 60);
  const [x1, y1, x2, y2] = on(v, keep);
  assert.ok(y1 > 600 && y2 <= 800 - room.bottom, `${y1}–${y2}`);
  assert.ok(Math.abs((x1 + x2) / 2 - 500) < 1);
  assert.ok(v.scale >= 0.3);
});

test("uprostřed velkého stromu zůstane hlavní osoba uprostřed", () => {
  const b = { minX: -10000, minY: -10000, width: 20000, height: 20000 };
  const [x1, y1, x2, y2] = on(openingView(b, keep, 1000, 800, room, 60), keep);
  assert.ok(Math.abs((x1 + x2) / 2 - 500) < 1 && Math.abs((y1 + y2) / 2 - (room.top + 800 - room.bottom) / 2) < 1);
});

test("počítadlo ukazuje nejvýš zapsané generace", () => {
  assert.deepEqual(generationRange(4, 11), { shown: 4, max: 11 });
  assert.deepEqual(generationRange(4, 2), { shown: 2, max: 2 });
  assert.deepEqual(generationRange(ALL_GENERATIONS, 11), { shown: 11, max: 11 });
  assert.deepEqual(generationRange(4, 0), { shown: 0, max: 0 });
  assert.deepEqual(generationRange(4, null), { shown: 4, max: ALL_GENERATIONS });
  // prázdná místa jdou i za poslední zapsanou generaci, „všechny“ jsou jen zapsané
  assert.deepEqual(generationRange(6, 2, 1, 12), { shown: 6, max: 12 });
  assert.deepEqual(generationRange(ALL_GENERATIONS, 2, 1, 12), { shown: 2, max: 12 });
});
