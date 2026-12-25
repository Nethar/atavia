// Připravená políčka pro křest, kmotry, svědky a příčinu úmrtí. Syntetická data.
import { test } from "node:test";
import assert from "node:assert/strict";
import { emptyEvent } from "./edit.ts";
import { isBlank, keepDetailRows, prepareDetails, prepareEvents, withoutBlanks } from "./eventDetails.ts";

const event = (kind, details = [], more = {}) => ({ ...emptyEvent(kind), details, ...more });
const rows = (e) => e.details.map((d) => `${d.kind} ${d.value}`.trim());

test("svědci se doplní do dvou, za oddávajícího", () => {
  assert.deepEqual(rows(prepareDetails(event("marriage"))), ["witness", "witness"]);
  const one = event("marriage", [{ kind: "officiant", value: "Cyril" }, { kind: "witness", value: "Adam" }]);
  assert.deepEqual(rows(prepareDetails(one)), ["officiant Cyril", "witness Adam", "witness"]);
  const three = event("marriage", ["A", "B", "C"].map((value) => ({ kind: "witness", value })));
  assert.equal(prepareDetails(three).details.length, 3);
  assert.deepEqual(rows(prepareDetails(event("marriage", [{ kind: "witnesses", value: "Adam a Bohumil" }]))), ["witnesses Adam a Bohumil"]);
  assert.deepEqual(rows(prepareDetails(event("divorce"))), []);
});

test("u úmrtí je připravená jedna příčina, před zaopatřením", () => {
  assert.deepEqual(rows(prepareDetails(event("death"))), ["cause"]);
  assert.deepEqual(rows(prepareDetails(event("death", [{ kind: "last_rites", value: "P. Jan" }]))), ["cause", "last_rites P. Jan"]);
  assert.deepEqual(rows(prepareDetails(event("death", [{ kind: "cause", value: "sešlost" }]))), ["cause sešlost"]);
  assert.equal(isBlank(prepareDetails(event("death"))), true);
});

test("křest se připraví hned za narozením, jen když chybí", () => {
  const list = prepareEvents([event("birth"), event("death")], emptyEvent);
  assert.deepEqual(list.map((e) => e.kind), ["birth", "baptism", "death"]);
  assert.deepEqual(rows(list[1]), ["godparent", "godparent"]);
  assert.equal(prepareEvents(list, emptyEvent).length, 3);
  assert.deepEqual(prepareEvents([event("death")], emptyEvent).map((e) => e.kind), ["death"]);
});

test("prázdná políčka nejsou změna", () => {
  const list = prepareEvents([event("birth", [], { id: 1, date: "1890" }), event("marriage")], emptyEvent);
  assert.deepEqual(withoutBlanks(list), [event("birth", [], { id: 1, date: "1890" })]);
  assert.equal(isBlank(event("baptism", [{ kind: "godparent", value: " " }])), true);
  assert.equal(isBlank(event("baptism", [{ kind: "godparent", value: "Eva" }])), false);
});

test("jméno v druhém políčku po uložení nepřeskočí do prvního", () => {
  const shown = [event("baptism", [{ kind: "godparent", value: "" }, { kind: "godparent", value: "Eva " }])];
  const fresh = [prepareDetails(event("baptism", [{ kind: "godparent", value: "Eva" }], { id: 7 }))];
  assert.deepEqual(rows(keepDetailRows(fresh, shown)[0]), ["godparent", "godparent Eva"]);
  // údaje změněné jinde (Zpět) platí načtené
  const other = [event("baptism", [{ kind: "godparent", value: "Jana" }], { id: 7 })];
  assert.deepEqual(rows(keepDetailRows(other, shown)[0]), ["godparent Jana"]);
});
