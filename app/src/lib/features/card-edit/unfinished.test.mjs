import assert from "node:assert/strict";
import test from "node:test";
import { compact, keepUnfinished } from "./unfinished.ts";

const event = (id, kind, date = "", details = []) => ({ id, kind, date, place: "", description: "", details, citations: [] });
const person = (events, more = {}) => ({ names: [{ given: "Jan", surname: "Testovací" }], attributes: [], events, ...more });
const single = ["birth", "death"];
const rows = (d) => d.events.map((e) => [e.id, e.kind, e.date]);

test("prázdná událost přidaná během ukládání po načtení nezmizí", () => {
  const shown = person([event(null, "birth"), event(null, "Test 1", "1955"), event(null, ""), event(null, "death")]);
  assert.deepEqual(rows(compact(shown)), [[null, "Test 1", "1955"]]);
  const fresh = person([event(null, "birth"), event(7, "Test 1", "1955"), event(null, "death")]);
  assert.deepEqual(rows(keepUnfinished(fresh, shown, single)), [
    [null, "birth", ""],
    [7, "Test 1", "1955"],
    [null, "", ""],
    [null, "death", ""],
  ]);
});

test("nabízené narození a úmrtí se po načtení nezdvojí", () => {
  const shown = person([event(null, "birth"), event(5, "Test 1", "1955"), event(null, "death")]);
  // smazaná událost a zároveň vrácené vyplněné narození
  const fresh = person([event(1, "birth", "1900"), event(null, "death")]);
  assert.deepEqual(rows(keepUnfinished(fresh, shown, single)), [[1, "birth", "1900"], [null, "death", ""]]);
});

test("prázdná příčina, další jméno a údaj zůstanou, vyplněné platí načtené", () => {
  const detail = (kind, value = "") => ({ kind, value });
  const shown = person([event(3, "death", "1950", [detail("cause"), detail("officiant", "Kněz")])], {
    names: [{ given: "Jan" }, { given: "" }],
    attributes: [detail("religion"), detail("title", "x")],
  });
  const fresh = person([event(3, "death", "1950", [detail("officiant", "Kněz")])], { names: [{ given: "Jan" }], attributes: [detail("title", "x")] });
  const kept = keepUnfinished(fresh, shown, single);
  assert.deepEqual(kept.events[0].details.map((d) => d.kind), ["cause", "officiant"]);
  assert.equal(kept.names.length, 2);
  assert.deepEqual(kept.attributes.map((a) => a.kind), ["religion", "title"]);
  // beze zbytku ve formuláři se načtené údaje nezmění
  assert.deepEqual(keepUnfinished(fresh, fresh, single), fresh);
});
