// Umístění portrétu podle obličeje.
import { test } from "node:test";
import assert from "node:assert/strict";
import { headCenter, imageRect, imageStyle } from "./geometry.ts";

const box = { x: 10, y: 20, w: 40, h: 40 };

test("obličej je uprostřed kruhu a obrázek kruh vždy celý vyplní", () => {
  assert.deepEqual(imageRect(box, { x: 0.5, y: 0.4, ratio: 0.5 }), { x: 10, y: 8, w: 40, h: 80 });
  // obličej u okraje: obrázek nevyjede z kruhu
  assert.deepEqual(imageRect(box, { x: 0.5, y: 0.1, ratio: 0.5 }), { x: 10, y: 20, w: 40, h: 80 });
  assert.deepEqual(imageRect(box, { x: 0.95, y: 0.5, ratio: 2 }), { x: -30, y: 20, w: 80, h: 40 });
  assert.equal(imageRect(box, undefined), box);
});

test("stejné umístění pro obrázek na kartě", () => {
  assert.match(imageStyle(0.8, { x: 0.5, y: 0.5, ratio: 0.4 }), /left:0%;top:-50%;width:100%;height:200%;/);
  assert.match(imageStyle(1, { x: 0.625, y: 0.1, ratio: 2 }), /left:-75%;top:0%;width:200%;height:100%;/);
  // než je střed známý, ukáže se u fotky na výšku její horní část
  assert.match(imageStyle(0.8, undefined), /left:0%;top:0%;width:100%;height:100%;object-fit:cover;object-position:50% 0$/);
});

test("z více obličejů platí největší", () => {
  assert.equal(headCenter([]), null);
  const [x, y] = headCenter([{ x: 0, y: 0, w: 0.1, h: 0.1 }, { x: 0.4, y: 0.2, w: 0.2, h: 0.5 }]);
  assert.ok(Math.abs(x - 0.5) < 1e-9 && Math.abs(y - 0.41) < 1e-9);
});
