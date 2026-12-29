// Komentáře při novém rozmístění: místo pro „otec neznámý“ a posun ostatních (syntetická data).
import { test } from "node:test";
import assert from "node:assert/strict";
import { fatherSpots, freeRect, moveComments } from "./viewComments.ts";

const box = (x, y) => ({ x, y, w: 160, h: 60 });
const note = (key, x, y) => ({ key, x, y, w: 80, h: 30 });
const family = (id, partner1, partner2, children) => ({ id, kind: "partners", partner1, partner2, position1: 0, position2: 0, children });
const at = (m, key) => [m.get(key).x, m.get(key).y];
const hit = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

test("neznámý otec: vedle matky, nad dítětem bez matky, a jen dokud otec chybí", () => {
  const spots = (families, y, flagged = []) =>
    fatherSpots([{ comment: note("c", 0, y), person: 1, box: box(0, 200) }], families, (p) => p < 10, new Set(flagged)).map((s) => s.family?.id ?? "nad");
  // matka (1) s dítětem (2)
  assert.deepEqual(spots([family(7, null, 1, [2])], 900), [7]);
  // dítě bez zapsané matky
  assert.deepEqual(spots([], 900), ["nad"]);
  // matka, která sama nemá otce: rozhodne, kde komentář stál
  assert.deepEqual(spots([family(7, null, 1, [2])], 100), ["nad"]);
  // z více rodin bez otce ta, jejíž dítě ho má zapsaného jako neznámého
  assert.deepEqual(spots([family(7, null, 1, [2]), family(8, null, 1, [3])], 900, [3]), [8]);
  // otec už je zapsaný a dítě má na ploše matku
  assert.deepEqual(spots([family(7, 20, 1, [2]), family(8, null, 5, [1])], 900), []);
});

test("dva neznámí otcové u jedné matky dostanou každý svou rodinu", () => {
  const f = (key) => ({ comment: note(key, 0, 900), person: 1, box: box(0, 200) });
  const spots = fatherSpots([f("a"), f("b")], [family(7, null, 1, [2]), family(8, 1, null, [3])], () => true, new Set([2, 3]));
  assert.deepEqual(spots.map((s) => [s.key, s.family?.id]), [["a", 7], ["b", 8]]);
});

test("spojený komentář se posune s osobou, i přes jiný komentář", () => {
  const before = new Map([["p", box(0, 0)], ["q", box(400, 0)]]);
  const after = new Map([["p", box(1000, 500)], ["q", box(1400, 500)]]);
  const moved = moveComments([note("b", 0, 200), note("a", 20, 100)], before, after, [{ from: "a", to: "p" }, { from: "b", to: "a" }]);
  assert.deepEqual(at(moved, "a"), [1020, 600]);
  assert.deepEqual(at(moved, "b"), [1000, 700]);
});

test("komentář bez čáry jde s blízkým boxem, vzdálený nadpis drží okraj a střed stromu", () => {
  const before = new Map([["p", box(0, 0)], ["q", box(400, 0)]]);
  const after = new Map([["p", box(0, 100)], ["q", box(800, 100)]]);
  const moved = moveComments([note("blizko", 420, 70), note("nadpis", 240, -200)], before, after, []);
  assert.deepEqual(at(moved, "blizko"), [820, 170]);
  assert.deepEqual(at(moved, "nadpis"), [440, -100]);
});

test("posunuté komentáře nepřekryjí boxy, popisky svateb ani sebe", () => {
  const before = new Map([["p", box(0, 0)], ["q", box(900, 900)]]);
  const after = new Map([["p", box(0, 0)], ["q", box(0, 80)]]);
  const label = { x: 160, y: 0, w: 100, h: 60 };
  const notes = [note("a", 10, 70), note("b", 20, 75), note("c", 170, 10)];
  const moved = [...moveComments(notes, before, after, [{ from: "a", to: "p" }], [label]).values()];
  const all = [...moved, ...after.values(), label];
  assert.equal(moved.length, 3);
  for (const a of moved) for (const b of all) if (a !== b) assert.ok(!hit(a, b), JSON.stringify([a, b]));
});

test("volné místo je co nejblíž", () => {
  assert.deepEqual(freeRect({ x: 0, y: 0, w: 10, h: 10 }, []), { x: 0, y: 0, w: 10, h: 10 });
  const r = freeRect({ x: 150, y: 20, w: 10, h: 10 }, [box(0, 0)]);
  assert.deepEqual([r.x, r.y], [174, 20]);
});
