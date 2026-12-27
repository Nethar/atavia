import assert from "node:assert/strict";
import { test } from "node:test";
import { describeChanges } from "./describe.ts";

const labels = {
  given: "Jméno",
  surname: "Příjmení",
  birthSurname: "Rodné příjmení",
  prefix: "Titul",
  suffix: "Titul za",
  otherName: "Další jméno",
  sex: "Pohlaví",
  living: "žijící",
  locked: "uzamčeno",
  notes: "Poznámky",
  place: "místo",
  description: "popis",
  event: (k) => ({ birth: "Narození", occupation: "Povolání" })[k] ?? k,
  attribute: (k) => k,
  other: "další údaje",
  more: (n) => `a další (${n})`,
};
const name = (given, surname, kind = "Primary") => ({ kind, given, surname, prefix_title: "", suffix_title: "" });
const event = (id, kind, date = "", place = "") => ({ id, kind, date, place, description: "", details: [] });
const person = (over = {}) => ({ sex: "M", living: true, locked: false, names: [name("Jan", "Vzorný")], events: [event(1, "birth", "1900")], attributes: [], notes: [], ...over });
const lines = (a, b) => describeChanges(person(a), person(b), labels);

test("změna jména, data a místa: co bylo a co má být", () => {
  assert.deepEqual(lines({}, { names: [name("Jan", "Nový")] }), ["Příjmení: Vzorný → Nový"]);
  assert.deepEqual(lines({}, { names: [name("Jan", "")] }), ["Příjmení: Vzorný → –"]);
  assert.deepEqual(lines({}, { names: [name("Jan", "Vzorný"), name("", "Stará", "Birth")] }), ["Rodné příjmení: – → Stará"]);
  assert.deepEqual(lines({}, { events: [event(1, "birth", "1901", "Lhota")] }), ["Narození: 1900 → 1901", "Narození, místo: – → Lhota"]);
});

test("nová a smazaná událost, poznámky a neznámá změna", () => {
  assert.deepEqual(lines({}, { events: [event(1, "birth", "1900"), event(null, "occupation", "1925")] }), ["Povolání: – → 1925"]);
  assert.deepEqual(lines({}, { events: [] }), ["Narození: 1900 → –"]);
  assert.deepEqual(lines({}, { notes: [{ kind: "note", text: "x" }] }), ["Poznámky"]);
  assert.deepEqual(lines({}, { groups: [1] }), ["další údaje"]);
  assert.deepEqual(lines({}, {}), ["další údaje"]);
});

test("dlouhý text se zkrátí a řádků je nejvýš šest", () => {
  const [line] = lines({}, { names: [name("Jan", "A".repeat(200))] });
  assert.ok(line.length < 100 && line.endsWith("…"));
  const many = lines({}, { events: Array.from({ length: 10 }, (_, i) => event(i + 2, "occupation", `19${10 + i}`)) });
  assert.equal(many.length, 6);
  assert.match(many[5], /^a další \(6\)$/);
});
