import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync } from "node:fs";
import { MAX_NEWS, news } from "./items.ts";
import { compareVersions, newsSince } from "./news.ts";

const items = [
  { id: "e", version: "next", help: "" },
  { id: "d", version: "2.2.0", help: "" },
  { id: "c", version: "2.1.31", help: "" },
  { id: "b", version: "2.1.30", help: "" },
  { id: "a", version: "2.1.9", help: "" },
];
const ids = (...args) => newsSince(items, ...args).map((n) => n.id).join("");

test("ukážou se jen novinky od verze, ze které se aktualizovalo", () => {
  assert.equal(ids("2.1.30", "2.1.31", false), "c");
  assert.equal(ids("2.1.8", "2.2.0", false), "dcba");
  assert.equal(ids("2.1.31", "2.1.31", false), "");
  // návrat ke starší verzi
  assert.equal(ids("2.2.0", "2.1.31", false), "");
});

test("bez zapamatované verze: nový uživatel nic, dosavadní novinky od první verze s oknem", () => {
  assert.equal(ids(null, "2.1.31", true), "");
  assert.equal(ids(null, "2.1.31", false), "cb");
});

test("seznam novinek: od nejnovější, nejvýš MAX_NEWS, každá má obrázek a žádný nezbývá", () => {
  assert.ok(news.length <= MAX_NEWS, `novinek je ${news.length}, nejstarší smazat`);
  const versions = news.map((n) => n.version).filter((v) => v !== "next");
  assert.deepEqual(versions, [...versions].sort((a, b) => compareVersions(b, a)));
  assert.ok(news.slice(news.filter((n) => n.version === "next").length).every((n) => n.version !== "next"), "příští verze patří nahoru");
  const dir = new URL("./img/", import.meta.url);
  const images = existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".webp")).sort() : [];
  assert.deepEqual(images, news.map((n) => `${n.id}.webp`).sort());
});
