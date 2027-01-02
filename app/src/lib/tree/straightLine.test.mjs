// Čára od rodičů k dítěti nesmí těsně nad dítětem uskočit, i když mají boxy různé šířky.
import { test } from "node:test";
import assert from "node:assert/strict";
import { registerHooks } from "node:module";

registerHooks({
  resolve: (id, ctx, next) =>
    id === "./util" ? { url: "data:text/javascript,export const shownYear = () => null;", shortCircuit: true } : next(/^\.\.?\//.test(id) && !/\.\w+$/.test(id) ? `${id}.ts` : id, ctx),
});
const { layoutTree } = await import("../treeLayout.ts");
const { snapStart, groupShifts, stick, stickPoints } = await import("./straightLine.ts");

/** `families`: [partner1, partner2, děti]; `widths`: šířky boxů podle čísla osoby. */
const make = (widths, families, root = 1, more = {}) => {
  const people = Object.keys(widths).map((id) => ({ id: +id, name: `Osoba ${id}`, sex: +id % 2 ? "Male" : "Female", birth: null, death: null, living: false, portrait: null }));
  const graph = { root, people, families: families.map(([partner1, partner2, children], i) => ({ id: i + 1, kind: "partners", partner1, partner2, position1: i, position2: i, children })), more_ancestors: [], more_descendants: [] };
  const l = layoutTree(graph, { ancestors: true, descendants: true, siblings: true, collapsedUp: new Set(), collapsedDown: new Set(), widths: new Map(Object.entries(widths).map(([k, w]) => [+k, w])), ...more });
  // boxy v jedné řadě se nepřekrývají
  for (const a of l.nodes) for (const b of l.nodes) if (a !== b && a.y === b.y && a.x <= b.x) assert.ok(a.x + (a.w ?? l.boxW) <= b.x + 0.01, `${a.person.id} přes ${b.person.id}`);
  return l;
};
const center = (l, id) => {
  const n = l.nodes.find((n) => n.person.id === id);
  return n.x + (n.w ?? l.boxW) / 2;
};
/** Čáry k dětem svazku vedou jen svisle. */
const straight = (l, family) => {
  const xs = [...l.edges.find((e) => e.key.startsWith(`c${family}-`)).d.matchAll(/[ML](-?[\d.]+),/g)].map((m) => +m[1]);
  return Math.max(...xs) - Math.min(...xs) < 0.01;
};

test("jediné dítě stojí pod středem spojnice různě širokých rodičů", () => {
  for (const [a, b, c] of [[100, 97, 141], [97, 100, 141], [200, 90, 110], [90, 200, 300], [140, 140, 140]]) {
    for (const connectors of ["square", "slanted"]) {
      const l = make({ 1: a, 2: b, 3: c }, [[1, 2, [3]]], 1, { connectors });
      const u = l.edges.find((e) => e.union);
      assert.ok(Math.abs(center(l, 3) - u.mid[0]) < 0.01, `${a} ${b} ${c}`);
      assert.ok(straight(l, 1));
    }
  }
});

test("platí i hlouběji ve stromu a u dítěte se širokou rodinou", () => {
  // 1+2 → 3 (s partnerem 4) → 5, 6; 5 má s 8 jediné dítě 9
  const l = make({ 1: 100, 2: 97, 3: 130, 4: 90, 5: 150, 6: 101, 8: 120, 9: 180 }, [[1, 2, [3]], [3, 4, [5, 6]], [5, 8, [9]]]);
  assert.ok(straight(l, 3));
});

test("malý zlom u prostředního ze tří dětí zmizí", () => {
  const l = make({ 1: 120, 2: 100, 3: 110, 4: 130, 5: 118 }, [[1, 2, [3, 4, 5]]]);
  const u = l.edges.find((e) => e.union);
  assert.ok(Math.abs(center(l, 4) - u.mid[0]) < 0.01);
});

test("dva svazky s jedním dítětem: každé pod svou spojnicí", () => {
  const l = make({ 1: 133, 2: 97, 4: 110, 3: 100, 5: 105 }, [[1, 2, [3]], [1, 4, [5]]]);
  assert.ok(straight(l, 1) && straight(l, 2));
});

test("předci: rodiče, kteří přesahují dítě jen o kousek, stojí přesně nad ním", () => {
  // 1 má rodiče 3 a 2; širší 3 a 2 mají úzké rodiče
  const l = make({ 1: 120, 3: 180, 2: 180, 5: 88, 4: 92, 7: 90, 6: 86 }, [[3, 2, [1]], [5, 4, [3]], [7, 6, [2]]], 1, { siblings: false });
  for (const [kid, a, b] of [[3, 5, 4], [2, 7, 6]]) {
    const u = l.edges.filter((e) => e.union).map((e) => e.mid[0]);
    assert.ok(u.some((x) => Math.abs(x - center(l, kid)) < 0.01), `${kid} pod ${a} a ${b}`);
  }
});

test("začátek čáry se posune jen o kousek", () => {
  assert.equal(snapStart(100, [60, 103, 140]), 103);
  assert.equal(snapStart(100, [60, 110]), 100);
  assert.equal(snapStart(100, []), 100);
});

test("děti dvou svazků na sebe nenajedou", () => {
  const g = (from, start, end, kid) => ({ from, start, end, kids: [kid], alone: true });
  // první chce vpravo, ale druhé mu stojí v cestě
  assert.deepEqual(groupShifts([g(80, 0, 100, 50), g(168, 118, 218, 168)], 0, 218, 18), [0, 0]);
  // druhé uhne vpravo a první se za ním vejde
  assert.deepEqual(groupShifts([g(80, 0, 100, 50), g(198, 118, 218, 168)], 0, 260, 18), [30, 30]);
});

test("tažené dítě se přichytí přesně pod čáru od rodičů", () => {
  const lines = [{ from: 100.5, parents: ["a", "b"], kids: [{ key: "c", x: 60 }, { key: "d", x: 150 }] }];
  const points = (...keys) => stickPoints(lines, (k) => keys.includes(k), keys[0]);
  assert.deepEqual(points("c"), [40.5]);
  assert.equal(stick(points("c"), 35, 12), 40.5);
  assert.equal(stick(points("c"), 20, 12), undefined);
  // box, za který se táhne, má přednost
  assert.deepEqual(points("d", "c"), [-49.5, 40.5]);
  // s rodičem se posouvá i čára, takže se není k čemu přichytit
  assert.deepEqual(points("c", "a"), []);
});
