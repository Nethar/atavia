// Zjednodušený strom okna Co přibylo: co se ukáže, když se všechno nevejde, a rozmístění boxů.
import { test } from "node:test";
import assert from "node:assert/strict";
import { branches, captions, growths, excess, place } from "./layout.ts";

const fact = (gain = null) => ({ state: "unknown", gain });
const node = (id, child, status = "known", more = {}) => ({
  person: { id }, child, mother: id % 2 === 1, status, unverified: false, parent_verified: false, birth: fact(), death: fact(), through: [], ...more,
});
const news = (nodes, unions = []) => ({ nodes, unions, others: [], summary: {} });
const items = (b) => [b.item, ...b.up.flatMap(items)];
const size = () => ({ w: 130, h: 42 });
const lay = (b) => place(b, size, () => 130);
const over = (b) => excess(lay(b));
/** Úplné předky, od generace `from` noví. */
const full = (generations, from) =>
  Array.from({ length: 2 ** generations - 1 }, (_, i) => i + 1).map((n) => node(n, n === 1 ? null : n >> 1, n < 2 ** from ? "known" : "new"));

test("malý strom je úplný a nový údaj je vyznačený", () => {
  const nodes = full(4, 3).map((n) => (n.person.id === 5 ? { ...n, birth: fact("record") } : n));
  const list = items(branches(news(nodes, [{ child: 2, marriage: fact("record") }]), over, false, new Set()));
  assert.equal(list.length, 15);
  assert.ok(list.every((i) => !i.hidden.fresh && !i.hidden.gained));
  // 5 má nový zápis, 4 a 5 nově doloženou svatbu
  assert.deepEqual(list.filter((i) => i.changed && i.node.status === "known").map((i) => i.id), [4, 5]);
});

test("velký strom se vejde, nikdo se neztratí a číslo na boxu ho rozbalí", () => {
  const all = news(full(9, 3));
  const tree = branches(all, over, false, new Set());
  const list = items(tree);
  assert.ok(over(tree) <= 1);
  assert.ok(list.length > 40, `jen ${list.length} boxů`);
  assert.equal(list.length + list.reduce((s, i) => s + i.hidden.fresh + i.hidden.gained, 0), 511);
  const at = list.find((i) => i.hidden.fresh);
  assert.ok(items(branches(all, over, false, new Set([at.id]))).length > list.length);
  assert.equal(items(branches(all, over, true, new Set())).length, 511);
});

test("přednost mají větve, které nejvíc povyrostly, i delší období ukáže dost", () => {
  // u předka 4 přibyly čtyři generace, u ostatních po jednom rodiči
  const nodes = full(6, 6);
  const big = (id, child, depth) => (depth ? [node(id, child, "new"), ...big(id * 2, id, depth - 1), ...big(id * 2 + 1, id, depth - 1)] : []);
  nodes.push(...big(64, 32, 4), ...Array.from({ length: 30 }, (_, i) => node(1000 + 2 * i, 33 + i, "new")));
  const shown = items(branches(news(nodes), over, false, new Set())).filter((i) => i.node.status === "new");
  assert.equal(growths(nodes)[0].members.length, 15);
  assert.equal(shown.filter((i) => i.id < 1000).length, 15);

  const count = (from) => items(branches(news(full(9, from)), over, false, new Set())).filter((i) => i.node.status === "new").length;
  assert.ok(count(2) >= count(4), `${count(2)} < ${count(4)}`);
});

test("boxy ani popisky se nepřekrývají", () => {
  const all = news(full(9, 3), full(8, 3).map((n) => ({ child: n.person.id, marriage: fact() })));
  const l = lay(branches(all, over, false, new Set()));
  const texts = captions(l, growths(all.nodes).map((g) => ({ ids: new Set(g.members.map((m) => m.person.id)), text: "Lhota: 63" })), (s) => s.length * 8);
  assert.ok(texts.length > 0);
  const rects = [...l.boxes, ...texts.map((c) => ({ x: c.x - c.w / 2, y: c.y - 14, w: c.w, h: 14 }))];
  for (const [i, a] of rects.entries()) {
    for (const b of rects.slice(i + 1)) assert.ok(a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y || b.y + b.h <= a.y);
  }
  assert.ok(l.boxes.every((a) => a.x >= -0.01 && a.y >= 0 && a.x + a.w <= l.width + 0.01 && a.y + a.h <= l.height + 0.01));
});

test("tisíce předků se rozmístí rychle", () => {
  const all = news(full(13, 3));
  const start = performance.now();
  const list = items(branches(all, over, false, new Set()));
  assert.ok(performance.now() - start < 8000, `${Math.round(performance.now() - start)} ms`);
  assert.ok(list.length > 40);
});

test("volné místo se zaplní, i když je strom mnohem širší", () => {
  // strana matky přibyla méně, ale vejde se k ní aspoň něco
  const big = (id, child, depth) => (depth ? [node(id, child, "new"), ...big(id * 2, id, depth - 1), ...big(id * 2 + 1, id, depth - 1)] : []);
  const nodes = [node(1, null), node(2, 1), node(3, 1), ...big(4, 2, 6), ...big(5, 2, 6), ...big(6, 3, 3), ...big(7, 3, 2)];
  const tree = branches(news(nodes), over, false, new Set());
  assert.ok(over(tree) > 0.85, `využito jen ${over(tree)}`);
  assert.equal(tree.up.length, 2);
});
