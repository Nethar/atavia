import { test } from "node:test";
import assert from "node:assert/strict";
import { keepBlankEvents, keepBlankRows } from "./eventDetails.ts";

const event = (id, kind, date = "") => ({ id, kind, date, place: "", description: "", details: [], citations: [] });
const single = ["birth", "baptism", "death"];
const rows = (events) => events.map((e) => [e.id, e.kind]);

test("prázdná událost přidaná během ukládání po načtení nezmizí", () => {
  const shown = [event(null, "birth"), event(null, "Test 1", "1955"), event(null, ""), event(null, "death")];
  const fresh = [event(null, "birth"), event(7, "Test 1", "1955"), event(null, "death")];
  assert.deepEqual(rows(keepBlankEvents(fresh, shown, single)), [[null, "birth"], [7, "Test 1"], [null, ""], [null, "death"]]);
});

test("nabízené narození, křest a úmrtí se po načtení nezdvojí", () => {
  const shown = [event(null, "birth"), event(null, "baptism"), event(5, "Test 1", "1955"), event(null, "death")];
  // smazaná událost a zároveň vrácené vyplněné narození
  const fresh = [event(1, "birth", "1900"), event(null, "baptism"), event(null, "death")];
  assert.deepEqual(rows(keepBlankEvents(fresh, shown, single)), [[1, "birth"], [null, "baptism"], [null, "death"]]);
});

test("prázdný údaj zůstane na svém místě, vyplněné platí načtené", () => {
  const keep = (fresh, shown) => keepBlankRows(fresh, shown, (a) => !a.value, (a, b) => a.kind === b.kind);
  const [empty, old, saved] = [{ kind: "religion", value: "" }, { kind: "title", value: "x" }, { kind: "title", value: "y" }];
  assert.deepEqual(keep([saved], [empty, old]), [empty, saved]);
  assert.deepEqual(keep([saved], [old]), [saved]);
});
