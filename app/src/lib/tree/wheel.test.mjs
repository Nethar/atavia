// Posun plochy kolečkem myši.
import { test } from "node:test";
import assert from "node:assert/strict";
import { wheelPan } from "./wheel.ts";

test("samotné kolečko posouvá svisle, gesto oběma směry", () => {
  assert.deepEqual(wheelPan({ deltaX: 0, deltaY: 120, shiftKey: false }), { dx: 0, dy: 120 });
  assert.deepEqual(wheelPan({ deltaX: 30, deltaY: -20, shiftKey: false }), { dx: 30, dy: -20 });
});

test("se Shiftem jde kolečko nahoru doleva a dolů doprava", () => {
  assert.deepEqual(wheelPan({ deltaX: 0, deltaY: -120, shiftKey: true }), { dx: -120, dy: 0 });
  assert.deepEqual(wheelPan({ deltaX: 0, deltaY: 120, shiftKey: true }), { dx: 120, dy: 0 });
});

test("vodorovný posun od systému se nezdvojí", () => {
  assert.deepEqual(wheelPan({ deltaX: 120, deltaY: 0, shiftKey: true }), { dx: 120, dy: 0 });
});
