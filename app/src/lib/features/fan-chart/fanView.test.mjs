// Pohled na výseč nalezenou hledáním ve vějíři.
import { test } from "node:test";
import assert from "node:assert/strict";
import { MAX_SCALE, segmentView } from "./fanView.ts";

const segment = (size) => ({ x: 100, y: -50, lines: [{ text: "Jan", bold: true, size, y: 0 }] });
const centered = (v) => [100 * v.scale + v.tx, -50 * v.scale + v.ty];

test("čitelná výseč se jen posune doprostřed", () => {
  const v = segmentView(1.2, segment(14), 800, 600);
  assert.equal(v.scale, 1.2);
  assert.deepEqual(centered(v), [400, 300]);
});

test("drobné písmo se přiblíží, zbytečně velké oddálí", () => {
  assert.equal(segmentView(0.5, segment(2), 800, 600).scale, 7);
  assert.equal(segmentView(30, segment(10), 800, 600).scale, 4);
  assert.equal(segmentView(1, segment(0.01), 800, 600).scale, MAX_SCALE);
});
