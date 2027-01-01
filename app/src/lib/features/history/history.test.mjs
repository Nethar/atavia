import test from "node:test";
import assert from "node:assert/strict";
import { byDays, dayTitle, rowsOf, searchText } from "./history.ts";

const e = (id, at, label = `úprava ${id}`) => ({ id, at, label, person: null, detail: null });
const now = new Date(2026, 11, 31, 12);
const iso = (day, hour) => new Date(2026, 11, day, hour).toISOString();

test("řádky od nejnovější úpravy a o kolik kroků se posunout", () => {
  const rows = rowsOf({ done: [e(3, ""), e(4, "")], undone: [e(5, ""), e(6, "")], earlier: [e(2, ""), e(1, "")] });
  assert.deepEqual(
    rows.map((r) => [r.entry?.id ?? "start", r.steps]),
    [[6, 2], [5, 1], [4, 0], [3, -1], ["start", -2], [2, null], [1, null]],
  );
});

test("dny s nadpisy, stav při otevření zůstane u úpravy nad ním", () => {
  const days = byDays(rowsOf({ done: [e(3, iso(31, 9))], undone: [], earlier: [e(2, iso(30, 23)), e(1, iso(28, 8))] }), "cs-CZ", now);
  assert.deepEqual(days.map((d) => d.title), ["Dnes", "Včera", "Pondělí 28. prosince 2026"]);
  assert.deepEqual(days.map((d) => d.rows.length), [2, 1, 1]);
  // bez úprav od otevření je nahoře první den
  const earlier = byDays(rowsOf({ done: [], undone: [], earlier: [e(1, iso(31, 8))] }), "cs-CZ", now);
  assert.deepEqual(earlier.map((d) => d.rows.length), [2]);
  assert.equal(byDays(rowsOf({ done: [], undone: [] }), "cs-CZ", now).length, 1);
  assert.equal(dayTitle(new Date(2026, 11, 30), "en-GB", now), "Yesterday");
});

test("hledá se bez diakritiky v popisu, osobách i hodnotách", () => {
  const entry = { ...e(1, "", "úprava osoby Jan Novák"), detail: { items: [{ who: "Eva Malá", what: "event", new: "Třeboň" }] } };
  for (const word of ["novak", "mala", "trebon", "dvorak"]) assert.ok(searchText(entry, "Jan Dvořák").includes(word), word);
});
