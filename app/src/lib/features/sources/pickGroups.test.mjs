import { test } from "node:test";
import assert from "node:assert/strict";
import { firstItems, pickGroups } from "./pickGroups.ts";

const item = (name, people, sources = []) => ({ name, people, sources });
const plain = (groups) => groups.map((g) => [g.kind, g.person, g.items.map((i) => i.name).join(" ")]);
// 1 = osoba zápisu, 2 = otec, 3 = manželka, 8 a 9 = cizí
const order = { current: [1], near: [2, 3], book: null };

test("nahoře je osoba zápisu, pak příbuzní od nejbližších, ostatní a věci bez osoby", () => {
  const items = [item("nic", []), item("cizi9", [9]), item("zena", [3]), item("cizi8", [8]), item("otec", [2]), item("ja", [1]), item("cizi9b", [9])];
  assert.deepEqual(plain(pickGroups(items, order)), [
    ["person", 1, "ja"],
    ["person", 2, "otec"],
    ["person", 3, "zena"],
    ["person", 9, "cizi9 cizi9b"],
    ["person", 8, "cizi8"],
    ["nobody", null, "nic"],
  ]);
});

test("svatba je u obou partnerů: ukáže se jednou u toho, kdo je blíž", () => {
  assert.deepEqual(plain(pickGroups([item("svatba", [3, 1])], order)), [["person", 1, "svatba"]]);
  assert.deepEqual(plain(pickGroups([item("svatba", [1, 3])], { ...order, current: [3], near: [1] })), [["person", 3, "svatba"]]);
});

test("vybraná kniha je hned pod osobou zápisu, její vlastní věci zůstanou u ní", () => {
  const items = [item("otec", [2]), item("kniha", [2, 9], [5]), item("ja", [1], [5]), item("jina", [9], [6]), item("volna", [], [5])];
  assert.deepEqual(plain(pickGroups(items, { ...order, book: 5 })), [
    ["person", 1, "ja"],
    ["book", null, "kniha volna"],
    ["person", 2, "otec"],
    ["person", 9, "jina"],
  ]);
});

test("zápis bez osoby: jeden seznam v původním pořadí", () => {
  assert.deepEqual(plain(pickGroups([item("b", [9]), item("a", [1])], { current: [], near: [], book: 5 })), [["all", null, "b a"]]);
  assert.deepEqual(pickGroups([], { current: [], near: [], book: null }), []);
});

test("vykreslí se jen začátek dlouhého seznamu", () => {
  const groups = pickGroups([item("a", [1]), item("b", [1]), item("c", [2]), item("d", [2]), item("e", [3])], order);
  assert.deepEqual(plain(firstItems(groups, 3)), [["person", 1, "a b"], ["person", 2, "c"]]);
  assert.equal(firstItems(groups, 99).length, 3);
});
