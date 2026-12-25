import { test } from "node:test";
import assert from "node:assert/strict";
import { applyRecord, sameContent } from "./recordDraft.ts";

const cite = (more = {}) => ({ source: 1, page: "pag. 75", url: "", note: "", images: [], ...more });
const share = () => 900;

test("nový zápis u narození a křtu je jeden sdílený zápis", () => {
  const out = applyRecord({ lists: [[], [], []], here: 0, index: null, saved: cite(), checked: [true, true, false] }, share);
  assert.deepEqual(out.map((l) => l.length), [1, 1, 0]);
  assert.equal(out[0][0].share, 900);
  assert.equal(out[1][0].share, 900);
  assert.equal(out[0][0].shared, 1);
});

test("zápis u jediného údaje zůstane samostatný", () => {
  const [[c]] = applyRecord({ lists: [[]], here: 0, index: null, saved: cite(), checked: [true] }, share);
  assert.equal(c.share ?? null, null);
});

test("údaje jiných osob připojí jen jedna citace a číslo zápisu je hned", () => {
  const link = [{ event: 7 }];
  const out = applyRecord({ lists: [[], []], here: 1, index: null, saved: cite({ link }), checked: [true, true], elsewhere: 1 }, share);
  assert.deepEqual(out[0][0].link, link);
  assert.equal(out[1][0].link, undefined);
  assert.equal(out[1][0].shared, 2);
  const [[one]] = applyRecord({ lists: [[]], here: 0, index: null, saved: cite({ link }), checked: [true] }, share);
  assert.equal(one.share, 900);
});

test("oprava se promítne všude, odškrtnutý údaj zápis ztratí a každá citace si nechá číslo", () => {
  const lists = [[cite({ id: 1, share: 5 })], [cite({ id: 9, source: 2 }), cite({ id: 2, share: 5 })], [cite({ id: 3, share: 5 })]];
  const saved = cite({ id: 1, share: 5, page: "pag. 76" });
  const out = applyRecord({ lists, here: 0, index: 0, saved, checked: [true, true, false] }, share);
  assert.equal(out[1][1].page, "pag. 76");
  assert.equal(out[1][1].id, 2);
  assert.equal(out[1][0].id, 9);
  assert.equal(out[2].length, 0);
});

test("stejný zápis zadaný dřív u křtu se převezme, nezdvojí", () => {
  const lists = [[cite({ id: 1 })], [cite({ id: 2 })]];
  const saved = cite({ id: 1, note: "Jan" });
  const out = applyRecord({ lists, here: 0, index: 0, saved, checked: [true, true] }, share);
  assert.equal(out[1].length, 1);
  assert.equal(out[1][0].id, 2);
  assert.equal(out[1][0].note, "Jan");
  assert.equal(out[1][0].share, 900);
});

test("osamostatněný zápis se změní jen tady", () => {
  const lists = [[cite({ id: 1, share: 5 })], [cite({ id: 2, share: 5 })]];
  const saved = cite({ id: 1, share: null, page: "pag. 1" });
  const out = applyRecord({ lists, here: 0, index: 0, saved, checked: [true, false], detached: true }, share);
  assert.equal(out[0][0].page, "pag. 1");
  assert.equal(out[0][0].share, null);
  assert.equal(out[1][0].share, 5);
  assert.equal(out[1][0].page, "pag. 75");
});

test("zápis vybraný z rodokmenu, který už u údaje je, se nezdvojí", () => {
  const lists = [[cite({ id: 1, share_with: 4 })], []];
  const saved = cite({ share_with: 4 });
  const out = applyRecord({ lists, here: 1, index: null, saved, checked: [true, true] }, share);
  assert.deepEqual(out.map((l) => l.length), [1, 1]);
});

test("stejný obsah nerozliší pořadí rámečků, rozliší jiný rámeček", () => {
  const f = (media, top) => ({ media, left: 0, top, width: 10, height: 10 });
  assert.ok(sameContent(cite({ frames: [f(1, 1), f(2, 1)] }), cite({ frames: [f(2, 1), f(1, 1)] })));
  assert.ok(!sameContent(cite({ frames: [f(1, 1)] }), cite({ frames: [f(1, 2)] })));
});

test("vybraný zápis, který už u jiného údaje je, se nezdvojí a odškrtnutím zmizí", () => {
  const picked = cite();
  const lists = [[cite({ id: 1 })], []];
  const saved = cite({ page: "pag. 76", share_with: 1 });
  const both = applyRecord({ lists, here: 1, index: null, saved, checked: [true, true], picked }, share);
  assert.deepEqual(both.map((l) => l.map((c) => [c.id, c.page, c.share_with])), [[[1, "pag. 76", 1]], [[null, "pag. 76", 1]]]);
  const moved = applyRecord({ lists, here: 1, index: null, saved, checked: [false, true], picked }, share);
  assert.deepEqual(moved.map((l) => l.length), [0, 1]);
});

test("hlavní událost je jen jedna; bez volby zůstane, jaká byla", () => {
  const lists = [[cite({ id: 1, share: 5, main: false })], [cite({ id: 2, share: 5, main: true })]];
  const save = (main, saved = cite({ share: 5 })) => applyRecord({ lists, here: 0, index: 0, saved, checked: [true, true], main }, share);
  const mains = (out) => out.map(([c]) => c.main);
  assert.deepEqual(mains(save(undefined)), [false, true]);
  assert.deepEqual(mains(save(0)), [true, false]);
  // hlavní je u jiné osoby: předá ji jen první z citací
  const out = save(null, cite({ share: 5, main_at: 7 }));
  assert.deepEqual(mains(out), [false, false]);
  assert.deepEqual(out.map(([c]) => c.main_at), [7, undefined]);
});
