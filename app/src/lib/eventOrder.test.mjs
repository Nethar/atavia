import assert from "node:assert/strict";
import test from "node:test";
import { eventPlace, lifeOrder } from "./eventOrder.ts";

const kinds = (list) => list.map((e) => e.kind);
const of = (...list) => list.map((kind, id) => ({ kind, id }));

test("události jdou podle života, prázdné úmrtí až za křest", () => {
  assert.deepEqual(kinds(lifeOrder(of("death", "birth", "baptism"))), ["birth", "baptism", "death"]);
  assert.deepEqual(kinds(lifeOrder(of("burial", "confirmation", "death", "baptism", "birth", "cremation"))), ["birth", "baptism", "confirmation", "death", "cremation", "burial"]);
});

test("ostatní události zůstanou v pořadí zadání", () => {
  assert.deepEqual(
    lifeOrder(of("military", "death", "residence", "military")).map((e) => e.id),
    [0, 2, 3, 1],
  );
});

test("nová událost jde na své místo", () => {
  const events = of("birth", "residence", "death");
  assert.equal(eventPlace(events, "baptism"), 1);
  assert.equal(eventPlace(events, "confirmation"), 2);
  assert.equal(eventPlace(events, "burial"), 3);
  assert.equal(eventPlace([], "birth"), 0);
  // okno nového příbuzného má bydliště až za úmrtím: další přijde za něj
  assert.equal(eventPlace(of("birth", "death", "residence"), "residence"), 3);
});
