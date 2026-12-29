// Vějíř s pokrytím a bez něj: známí předci jsou na stejném místě, prázdná místa přibudou.
import { test } from "node:test";
import assert from "node:assert/strict";
import { registerHooks } from "node:module";

registerHooks({
  resolve: (id, ctx, next) =>
    id === "$lib/treeLayout" ? { url: "data:text/javascript,export const years = () => '* 1850 † 1910';", shortCircuit: true } : next(id, ctx),
});
const { fanLayout } = await import("./fanLayout.ts");

const slot = (number, extra) => ({ number, person: { id: number, name: `Osoba ${number}`, sex: "Male" }, given: "Osoba", surname: `Č${number}`, country: null, has_parents: false, ...extra });
// 6 má zapsáno „otec neznámý“
const data = { root: 1, generations: 4, total: 3, slots: [1, 2, 3, 4, 5, 6, 8].map((n) => slot(n, { father_unknown: n === 6 })) };
const labels = { unknownCountry: "?", paternal: "otcova", maternal: "matčina", fatherUnknown: "otec neznámý", known: "známe", unknown: "neznáme", closed: "dál to nejde" };
const make = (o) => fanLayout(data, { span: 180, colors: "line", labels, ...o });
const known = (l) => l.segments.filter((s) => s.slot).map(({ number, d, x, y, angle, lines, fill }) => ({ number, d, x, y, angle, lines, fill }));

test("pokrytí známými předky nepohne", () => {
  for (const colors of ["line", "country", "none"]) assert.deepEqual(known(make({ colors })), known(make({ colors, coverage: true })));
});

test("prázdná místa jen s pokrytím nebo na vpisování", () => {
  const empty = (l) => l.segments.filter((s) => s.gap).map((s) => s.number);
  // místo neznámého otce je vidět vždy
  assert.deepEqual(empty(make({})), [12]);
  const all = empty(make({ coverage: true }));
  assert.deepEqual(empty(make({ blanks: true })), all);
  // ve druhé generaci 1, ve třetí 7, ve čtvrté 16 (dvě nad neznámým otcem jsou jedna plocha)
  assert.equal(all.length, 1 + 7 + 15);
  assert.equal(new Set(make({ coverage: true }).segments.map((s) => s.key)).size, make({ coverage: true }).segments.length);
});

test("šrafy, legenda a okraje", () => {
  const l = make({ coverage: true });
  assert.deepEqual(l.legend.map((i) => i.label), ["známe", "neznáme", "dál to nejde"]);
  assert.match(l.segments.find((s) => s.number === 12).fill, /url/);
  assert.ok(l.pattern && !l.edge);
  assert.ok(make({ colors: "none" }).edge);
  assert.deepEqual(make({}).legend.map((i) => i.label), ["otcova", "matčina"]);
});
