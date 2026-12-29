import { test } from "node:test";
import assert from "node:assert/strict";
import { registerHooks } from "node:module";
// jazyk rozhraní se v testu nenačítá
registerHooks({
  resolve: (s, c, next) => (s === "$lib/i18n" ? { url: "data:text/javascript,export const locale = () => 'cs'", shortCircuit: true } : next(s, c)),
});
const { autoGenerations, coveragePercent, coverageRows, coverageTotal } = await import("./coverage.ts");

const g = (generation, known, expected, remaining) => ({ generation, known, expected, remaining, repeated: 0, closed: 2 ** generation - expected });

test("nejstarší generace pod 1 % jsou v jednom řádku i s rodiči nejstarších předků", () => {
  const rows = coverageRows([g(1, 2, 2, 0), g(2, 3, 3, 0), g(3, 4, 6, 2), g(4, 5, 12, 3), g(5, 1, 400, 9), g(6, 2, 800, 0), g(7, 0, 1600, 4)]);
  assert.equal(rows.length, 5);
  assert.deepEqual(rows.map((r) => r.done), [true, true, false, false, false]);
  assert.deepEqual(rows[4], { from: 5, to: null, known: 3, expected: 1200, remaining: 13, done: false });
});

test("jediná prázdná generace zůstane samostatně", () => {
  const rows = coverageRows([g(1, 2, 2, 0), g(2, 0, 4, 4)]);
  assert.deepEqual(rows.map((r) => [r.from, r.to, r.remaining]), [[1, 1, 0], [2, 2, 4]]);
});

test("souhrn nepočítá prázdnou generaci", () => {
  assert.deepEqual(coverageTotal([g(1, 2, 2, 0), g(2, 3, 4, 1), g(3, 0, 8, 6)], 8), { upTo: 2, known: 5, expected: 6 });
  assert.equal(coverageTotal([g(1, 2, 2, 0), g(2, 3, 4, 1)], 1).upTo, 1);
});

test("procenta: 100 % jen úplná generace", () => {
  assert.match(coveragePercent(999, 1000), /^99\s%$/);
  assert.match(coveragePercent(4, 4), /^100\s%$/);
  assert.match(coveragePercent(35, 5936), /^0,6\s%$/);
  assert.match(coveragePercent(0, 8), /^0\s%$/);
});

test("počet mezikruží podle hloubky a tvaru", () => {
  assert.equal(autoGenerations(0, 180), 2);
  assert.equal(autoGenerations(5, 180), 6);
  assert.equal(autoGenerations(14, 180), 8);
  assert.equal(autoGenerations(14, 360), 9);
});
