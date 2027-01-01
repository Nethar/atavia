// Přesměrování dřívější adresy webu (.github/cloudflare/functions/_middleware.js).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { onRequest, target } from "../cloudflare/functions/_middleware.js";

test("stará adresa a www vedou na stejnou stránku nové", () => {
  assert.equal(target("https://atavia.nethar.cz/"), "https://atavia.cz/");
  assert.equal(target("https://atavia.nethar.cz/en/napoveda.html?a=1"), "https://atavia.cz/en/napoveda.html?a=1");
  assert.equal(target("http://www.atavia.cz/stazeni"), "https://atavia.cz/stazeni");
});

test("nová adresa, zkušební nahrání, aktualizace a soubory se nepřesměrují", () => {
  for (const u of ["https://atavia.cz/", "https://atavia-4vv.pages.dev/", "https://atavia.nethar.cz/update/latest.json", "https://atavia.nethar.cz/soubory/verze/a.exe"]) assert.equal(target(u), null);
});

test("odpověď je 301, ostatní požadavky jdou dál", () => {
  const res = onRequest({ request: new Request("https://atavia.nethar.cz/funkce"), next: () => "dál" });
  assert.equal(res.status, 301);
  assert.equal(res.headers.get("Location"), "https://atavia.cz/funkce");
  assert.equal(onRequest({ request: new Request("https://atavia.cz/funkce"), next: () => "dál" }), "dál");
});

test("soubory ke stažení, počítané aktualizace a videa procházejí funkcemi", () => {
  const { include, exclude } = JSON.parse(readFileSync(new URL("../../site/_routes.json", import.meta.url), "utf8"));
  assert.deepEqual(include, ["/*"]);
  const matches = (path) => exclude.some((rule) => new RegExp(`^${rule.replace(/[.]/g, "\\.").replace(/\*/g, ".*")}$`).test(path));
  for (const p of ["/soubory/verze/Atavia.2_2.1.0_x64-setup.exe", "/soubory/pocty.json", "/update/latest-start.json", "/update/latest-half-hourly.json", "/soubory/ukazky/nemcova.atavia", "/video/video-tree.mp4", "/napoveda.html"]) assert.equal(matches(p), false, p);
  for (const p of ["/img/en/vejir.webp", "/update/latest.json", "/style.css"]) assert.equal(matches(p), true, p);
});
