import { test } from "node:test";
import assert from "node:assert/strict";
import { MIN, UNIT, between, byKey, cover, drag } from "./frames.ts";

test("rámeček tažený zpět a přes okraj zůstane ve fotce", () => {
  assert.deepEqual(between({ x: 0.8, y: 0.6 }, { x: -0.1, y: 0.4 }), { left: 0, top: 400000, width: 800000, height: 200000 });
  const tiny = between({ x: 1, y: 1 }, { x: 1, y: 1 });
  assert.equal(tiny.left + tiny.width, UNIT);
  assert.equal(tiny.width, MIN);
});

test("roh a posun se zastaví na okraji", () => {
  const r = { left: 100000, top: 100000, width: 200000, height: 200000 };
  assert.deepEqual(drag(r, "move", 2, -2), { ...r, left: 800000, top: 0 });
  assert.deepEqual(drag(r, "rb", 0.1, 0.2), { ...r, width: 300000, height: 400000 });
  assert.equal(drag(r, "lt", 5, 5).width, MIN);
  // okraj mění jen svůj rozměr
  assert.deepEqual(drag(r, "r", 0.1, 0.2), { ...r, width: 300000 });
  assert.deepEqual(drag(r, "t", 0.1, 0.05), { ...r, top: 150000, height: 150000 });
});

test("náhled vyplní označená část od začátku", () => {
  const c = cover({ w: 1000, h: 500 }, { w: 120, h: 40 }, { left: 100000, top: 200000, width: 800000, height: 100000 });
  // 50 bodů výšky zápisu na 40 bodů okénka
  assert.equal(c.width, 800);
  assert.equal(c.left, -80);
  assert.equal(c.top, -80);
});

test("šipky rámeček posunou, se Shiftem mění velikost, jiné klávesy nic", () => {
  const r = { left: 100000, top: 100000, width: 300000, height: 200000 };
  assert.deepEqual(byKey(r, "ArrowDown", false), { ...r, top: 110000 });
  assert.deepEqual(byKey(r, "ArrowLeft", true), { ...r, width: 290000 });
  assert.equal(byKey(r, "Enter", false), null);
});
