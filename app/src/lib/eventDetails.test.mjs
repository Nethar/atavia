import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DETAIL_ORDER, detailPlace } from "./eventDetails.ts";

const add = (kinds) => {
  const list = [];
  for (const kind of kinds) list.splice(detailPlace(list, kind), 0, { kind });
  return list.map((d) => d.kind);
};

test("nový údaj má místo podle druhu, ne podle pořadí přidání", () => {
  assert.deepEqual(add(["witness", "witness", "officiant"]), ["officiant", "witness", "witness"]);
  assert.deepEqual(add(["officiant", "godparent"]), ["godparent", "officiant"]);
  assert.equal(detailPlace([{ kind: "officiant" }, { kind: "witness" }, { kind: "vlastní" }], "witness"), 2);
});

test("jádro má stejné pořadí a tlačítka u událostí mu neodporují", () => {
  const rust = readFileSync(new URL("../../../crates/atavia-core/src/card.rs", import.meta.url), "utf8");
  const sql = /DETAIL_ORDER: &str = "([^"]*)"/.exec(rust)[1];
  assert.deepEqual([...sql.matchAll(/WHEN '(\w+)' THEN/g)].map((m) => m[1]), DETAIL_ORDER);
  const labels = readFileSync(new URL("./labels.ts", import.meta.url), "utf8");
  const block = /EVENT_DETAILS[^{]*\{([^}]*)\}/.exec(labels)[1];
  for (const [, list] of block.matchAll(/\[([^\]]*)\]/g)) {
    const kinds = [...list.matchAll(/"(\w+)"/g)].map((m) => m[1]);
    assert.deepEqual(add([...kinds].reverse()), kinds);
  }
});
