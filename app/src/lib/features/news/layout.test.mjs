// Zjednodušený strom okna Co přibylo: zkracování řad, sbalení mnoha předků a rozmístění boxů.
import { test } from "node:test";
import assert from "node:assert/strict";
import { branches, place } from "./layout.ts";

const fact = (gain = null) => ({ state: "unknown", gain });
const node = (id, child, status = "known", more = {}) => ({
  person: { id }, child, mother: id % 2 === 1, status, unverified: false, parent_verified: false, birth: fact(), death: fact(), through: [], ...more,
});
const news = (nodes, unions = []) => ({ nodes, unions, others: [], summary: {} });
const items = (b) => [b.item, ...b.up.flatMap(items)];
const kinds = (b) => items(b).map((i) => (i.kind === "person" ? i.id : `${i.kind}${i.count}`));
const size = (i) => ({ w: i.kind === "person" ? 130 : 100, h: i.detail ? 87 : 38 });

test("dlouhá řada známých předků se zkrátí a klik ji rozbalí", () => {
  // 1 – 2 – 4 – 8 – 16 – 32 – 64, nový je nejstarší
  const line = [node(1, null), ...[2, 4, 8, 16, 32].map((n) => node(n, n / 2)), node(64, 32, "new")];
  assert.deepEqual(kinds(branches(news(line), false, new Set())), [1, 2, 4, 8, 16, 32, 64]);
  // zůstává rodič výchozí osoby a dítě nového předka
  assert.deepEqual(kinds(branches(news(line), true, new Set())), [1, 2, "fold3", 32, 64]);
  assert.deepEqual(kinds(branches(news(line), true, new Set([4]))).slice(0, 4), [1, 2, 4, "fold2"]);
});

test("nový údaj uprostřed řady ani svatba se neschovají", () => {
  const gained = node(16, 8, "known", { birth: fact("record") });
  const line = [node(1, null), node(2, 1), node(4, 2), node(8, 4), gained];
  const tree = branches(news(line), true, new Set());
  assert.ok(kinds(tree).includes(16));
  assert.equal(items(tree).find((i) => i.id === 16).detail, true);

  const couple = [node(1, null), node(2, 1), node(4, 2), node(8, 4), node(9, 4)];
  const wedding = branches(news(couple, [{ child: 4, marriage: fact("record") }]), true, new Set());
  assert.equal(wedding.up[0].up[0].marriage.gain, "record");
});

test("velký import se sbalí a boxy se nepřekrývají", () => {
  // osm úplných generací, od třetí noví
  const all = [];
  for (let n = 1; n < 512; n++) all.push(node(n, n === 1 ? null : n >> 1, n < 8 ? "known" : "new"));
  const tree = branches(news(all, all.map((n) => ({ child: n.person.id, marriage: fact() }))), true, new Set());
  const list = items(tree);
  assert.ok(list.length <= 60, `${list.length} boxů`);
  const people = list.filter((i) => i.kind === "person").length;
  const hidden = list.filter((i) => i.kind === "more").reduce((s, i) => s + i.count, 0);
  assert.equal(people + hidden, 511);

  const l = place(tree, size, () => 130);
  assert.equal(l.boxes.length, list.length);
  for (const [i, a] of l.boxes.entries()) {
    assert.ok(a.x >= -0.01 && a.y >= 0 && a.x + a.w <= l.width + 0.01 && a.y + a.h <= l.height + 0.01);
    for (const b of l.boxes.slice(i + 1)) {
      assert.ok(a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y || b.y + b.h <= a.y, `${a.item.id} přes ${b.item.id}`);
    }
  }
});
