// Čísla v okně Zmenšit snímky se musí dát sečíst.
import { test } from "node:test";
import assert from "node:assert/strict";
import { savings, sheet } from "./shrinkSheet.ts";

const MB = 1_000_000;
const add = (s, column) => [...s.groups, s.free, s.rest].reduce((n, r) => n + r[column], 0);

test("skupiny, prázdné místo a zbytek dají dohromady celý rodokmen", () => {
  const groups = [
    { before: 80.04 * MB, after: 20.04 * MB, on: true },
    { before: 12.04 * MB, after: 3.04 * MB, on: true },
    { before: 38.04 * MB, after: 11 * MB, on: false },
  ];
  const s = sheet(groups, 5.04 * MB, 168.3 * MB, MB / 10);
  assert.equal(s.total[0], 1683);
  assert.equal(add(s, 0), s.total[0]);
  assert.equal(add(s, 1), s.total[1]);
  assert.deepEqual(s.groups[2], [380, 380], "nezaškrtnutá skupina se nemění");
});

test("po zmenšení platí skutečná velikost souboru", () => {
  const s = sheet([{ before: 80 * MB, after: 20 * MB, on: true }], 0, 100 * MB, MB / 10, 40.3 * MB);
  assert.deepEqual(s, { groups: [[800, 200]], free: [0, 0], rest: [200, 203], total: [1000, 403] });
  assert.equal(add(s, 1), s.total[1]);
});

const sum = (list) => list.reduce((n, x) => n + x, 0);

test("úspora: velikosti dají dohromady celý rodokmen, úspora jen zaškrtnuté", () => {
  const groups = [
    { before: 80.04 * MB, after: 20.04 * MB, on: true },
    { before: 12.04 * MB, after: 3.04 * MB, on: true },
    { before: 38.04 * MB, after: 11 * MB, on: false },
  ];
  const s = savings(groups, 5.04 * MB, 155.3 * MB, 168.3 * MB, MB / 10);
  assert.equal(s.total, 1683);
  assert.equal(sum(s.groups.map((g) => g.size)) + s.free + s.others + s.data, s.total);
  assert.equal(s.others, 252);
  assert.equal(s.groups[2].saves, 270, "i nezaškrtnutá skupina ukáže, co by ušetřila");
  assert.equal(s.saved, 600 + 90 + 50, "do celku se počítají jen zaškrtnuté");
  assert.equal(s.after, s.total - s.saved);
});

test("nic nezaškrtnuté neušetří nic a zaokrouhlení nedá záporná čísla", () => {
  const s = savings([{ before: 1.96 * MB, after: MB, on: false }], 0, 1.96 * MB, 2 * MB, MB / 10);
  assert.deepEqual(s, { groups: [{ size: 20, saves: 10 }], free: 0, others: 0, data: 0, total: 20, saved: 0, after: 20 });
});
