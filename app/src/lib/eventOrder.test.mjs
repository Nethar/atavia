import assert from "node:assert/strict";
import test from "node:test";
import { byDate, eventPlace, keepOrder, lifeOrder } from "./eventOrder.ts";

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

test("podle data, událost bez data zůstane za svou předchozí", () => {
  assert.deepEqual(byDate([19551010, 19501005]), [1, 0]);
  assert.deepEqual(byDate([null, 1955, null, 1950]), [0, 3, 1, 2]);
  assert.deepEqual(byDate([null, null]), [0, 1]);
  assert.deepEqual(byDate([1950, 1950, null]), [0, 1, 2]);
});

test("po uložení zůstanou události tam, kde ve formuláři jsou", () => {
  const row = (id, kind) => ({ id, kind });
  const ids = (list) => list.map((e) => e.id);
  // jádro vrátilo pořadí podle data, uložená nová událost dostala číslo 9
  const shown = [row(1, "birth"), row(5, "military"), row(null, "Úraz"), row(null, "death")];
  assert.deepEqual(ids(keepOrder([row(1, "birth"), row(9, "Úraz"), row(5, "military"), row(null, "death")], shown, [])), [1, 5, 9, null]);
  // ruční pořadí bydlišť (i vrácené tlačítkem Zpět) platí podle načtených
  assert.deepEqual(ids(keepOrder([row(3, "residence"), row(2, "residence"), row(5, "military")], [row(2, "residence"), row(5, "military"), row(3, "residence")], ["residence"])), [3, 5, 2]);
  // vrácená smazaná událost
  assert.deepEqual(ids(keepOrder([row(1, "birth"), row(7, "military"), row(8, "military")], [row(1, "birth"), row(8, "military")], [])), [1, 7, 8]);
});
