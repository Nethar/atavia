// Čísla v okně Zmenšit snímky se musí dát sečíst.
import { test } from "node:test";
import assert from "node:assert/strict";
import { sheet } from "./shrinkSheet.ts";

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
