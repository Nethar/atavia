import assert from "node:assert/strict";
import { test } from "node:test";
import { insideView, sameCentre } from "./resize.ts";

const small = { width: 400, height: 300 };
const big = { width: 1000, height: 700 };

test("po změně plochy zůstane uprostřed totéž místo", () => {
  const v = { tx: 10, ty: -20, scale: 0.5 };
  const centre = (w, size) => [(size.width / 2 - w.tx) / w.scale, (size.height / 2 - w.ty) / w.scale];
  const next = sameCentre(v, small, big);
  assert.deepEqual(centre(next, big), centre(v, small));
  assert.deepEqual(sameCentre(next, big, small), v);
});

test("pozná, jestli je vidět celý strom", () => {
  const b = { minX: -100, minY: 0, width: 400, height: 200 };
  assert.equal(insideView({ tx: 100, ty: 0, scale: 1 }, b, small), true);
  assert.equal(insideView({ tx: 90, ty: 0, scale: 1 }, b, small), false);
  assert.equal(insideView({ tx: 100, ty: 110, scale: 1 }, b, small), false);
});
