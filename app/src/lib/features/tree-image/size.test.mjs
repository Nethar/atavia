import { test } from "node:test";
import assert from "node:assert/strict";
import { MAX_PIXELS, MAX_SIDE, imageScale } from "./size.ts";

test("malý strom se zkopíruje zvětšený, obří nikdy nepřekročí omezení", () => {
  assert.deepEqual(imageScale(800, 600, 12), { scale: 3, readable: true });
  for (const [w, h] of [[6000, 2000], [60_000, 1500], [400_000, 3000], [30_000, 30_000], [900, 200_000]]) {
    const { scale } = imageScale(w, h, 12);
    assert.ok(w * scale * h * scale <= MAX_PIXELS * 1.0001, `${w} × ${h}`);
    assert.ok(Math.max(w, h) * scale <= MAX_SIDE * 1.0001, `${w} × ${h}`);
  }
});

test("pozná, že písmo už nepůjde přečíst", () => {
  assert.equal(imageScale(6000, 2000, 12).readable, true);
  assert.equal(imageScale(60_000, 1500, 12).readable, false);
});

test("drobné písmo vějíře se zvětší víc", () => {
  assert.equal(imageScale(1000, 600, 2).scale, Math.sqrt(MAX_PIXELS / 600_000));
  assert.equal(imageScale(500, 300, 2).scale, 7);
});
