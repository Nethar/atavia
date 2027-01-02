// node --test .github/scripts/files-cloudflare.test.mjs   (vydávání souborů, .github/cloudflare/functions/soubory)
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";

import { onRequest as start } from "../cloudflare/functions/update/latest-start.json.js";
import { countName } from "../cloudflare/lib/counted.js";
import { count, downloadsByDay, queriesByDay } from "../cloudflare/lib/counts.js";
import { months, shares } from "../../site/podily.js";

const { counts, onRequest, parseRange, resolve } = await import("../cloudflare/functions/soubory/%5B%5Bpath%5D%5D.js");

/** Úložiště v paměti se stejným chováním podmíněného zápisu jako R2. */
function fakeBucket() {
  const files = new Map();
  return {
    files,
    async head(key) {
      await new Promise((r) => setTimeout(r, 1));
      return files.get(key) ?? null;
    },
    async get(key, { range } = {}) {
      const f = files.get(key);
      if (!f) return null;
      return { ...f, text: async () => f.data, body: range ? f.data.slice(range.offset, range.offset + range.length) : f.data };
    },
    async put(key, data, { customMetadata, onlyIf } = {}) {
      const old = files.get(key);
      if (onlyIf instanceof Headers ? old : onlyIf && old?.etag !== onlyIf.etagMatches) return null;
      const etag = createHash("md5").update(data).digest("hex");
      const f = { key, data, size: data.length, etag, httpEtag: `"${etag}"`, customMetadata, uploaded: new Date(0) };
      files.set(key, f);
      return f;
    },
    async list({ prefix }) {
      return { objects: [...files.values()].filter((f) => f.key.startsWith(prefix)), truncated: false };
    },
  };
}

async function ask(bucket, path, { headers, method = "GET", query = "" } = {}) {
  const waiting = [];
  const res = await onRequest({
    request: new Request(`https://example.org/soubory/${path}${query}`, { headers, method }),
    env: { SOUBORY: bucket },
    params: { path: path.split("/") },
    next: () => new Response("404", { status: 404 }),
    waitUntil: (p) => waiting.push(p),
  });
  await Promise.all(waiting);
  return res;
}

test("cesty", () => {
  assert.deepEqual(resolve(["aktualizace", "A_1.exe"]), { key: "verze/A_1.exe", name: "A_1.exe", count: "update_A_1.exe" });
  for (const bad of [["pocty", "A"], ["verze"], ["verze", ".."], ["verze", "a", "b"], ["verze", "a b"]]) assert.equal(resolve(bad), null);
});

test("části souboru", () => {
  assert.deepEqual(parseRange("bytes=2-5", 10), { offset: 2, length: 4 });
  assert.deepEqual(parseRange("bytes=-3", 10), { offset: 7, length: 3 });
  assert.deepEqual(parseRange("bytes=8-99", 10), { offset: 8, length: 2 });
  assert.equal(parseRange("bytes=10-", 10), "bad");
  assert.equal(parseRange(null, 10), null);
});

test("souběžná stažení se neztratí", async () => {
  const bucket = fakeBucket();
  const done = await Promise.all(Array.from({ length: 12 }, () => count(bucket, "A")));
  await bucket.put("verze/A", "x");
  assert.deepEqual((await counts(bucket)).map((f) => [f.n, f.c]), [["A", done.filter(Boolean).length]]);
  assert.ok(done.every(Boolean));
});

test("stažení, pokračování, kontrola a počty", async () => {
  const bucket = fakeBucket();
  await bucket.put("verze/A.exe", "0123456789");
  await bucket.put("ukazky/b.pdf", "pdf");
  const whole = await ask(bucket, "verze/A.exe");
  assert.equal(await whole.text(), "0123456789");
  assert.match(whole.headers.get("Content-Disposition"), /A\.exe/);
  const part = await ask(bucket, "verze/A.exe", { headers: { Range: "bytes=4-6" } });
  assert.deepEqual([part.status, await part.text(), part.headers.get("Content-Range")], [206, "456", "bytes 4-6/10"]);
  // soubor se mezitím změnil: posílá se znovu celý
  assert.equal((await ask(bucket, "verze/A.exe", { headers: { Range: "bytes=4-6", "If-Range": '"jiny"' } })).status, 200);
  assert.equal((await ask(bucket, "verze/A.exe", { headers: { Range: "bytes=50-" } })).status, 416);
  await ask(bucket, "verze/A.exe", { query: "?kontrola" });
  await ask(bucket, "verze/A.exe", { method: "HEAD" });
  await ask(bucket, "aktualizace/A.exe");
  assert.equal((await ask(bucket, "ukazky/b.pdf")).status, 200);
  assert.equal((await ask(bucket, "verze/neni.exe")).status, 404);
  const pocty = await (await ask(bucket, "pocty.json")).json();
  assert.deepEqual(pocty.map((f) => [f.n, f.c]), [["A.exe", 2], ["update_A.exe", 1]]);
});

test("dny se uzavírají do souhrnu a počty zůstanou", async () => {
  const bucket = fakeBucket();
  const at = (d, h = 12) => new Date(Date.UTC(2027, 0, d, h));
  await count(bucket, "A", { now: at(1) });
  await count(bucket, "A", { now: at(1) });
  await bucket.put("pocty/update_A/3", "4", { customMetadata: { n: "4" } }); // starší zápis bez dne
  await count(bucket, "B", { now: at(2, 23) }); // v Praze už 3. ledna
  await count(bucket, "A", { now: at(5) });
  const all = { "2027-01-01": { A: 2, update_A: 4 }, "2027-01-03": { B: 1 }, "2027-01-05": { A: 1 } };
  assert.deepEqual(await downloadsByDay(bucket, at(5)), all);
  const summary = () => JSON.parse(bucket.files.get("souhrn/pocty.json").data);
  assert.deepEqual(summary(), { until: "2027-01-03", days: { "2027-01-01": { A: 2, update_A: 4 }, "2027-01-03": { B: 1 } } });
  // uzavřené dny se už znovu nesčítají, otevřené ano
  for (const key of [...bucket.files.keys()]) if (/2027-01-0[13]/.test(key)) bucket.files.delete(key);
  await count(bucket, "A", { now: at(5) });
  assert.deepEqual(await downloadsByDay(bucket, at(5)), { ...all, "2027-01-05": { A: 2 } });
});

test("dotaz programu na novou verzi se vydá i započítá", async () => {
  const bucket = fakeBucket();
  const waiting = [];
  const askFor = (status, query = "") =>
    start({
      request: new Request(`https://example.org/update/latest-start.json${query}`),
      env: { SOUBORY: bucket },
      next: async () => new Response('{"version":"2.1.33"}', { status }),
      waitUntil: (p) => waiting.push(p),
    });
  assert.equal(await (await askFor(200)).text(), '{"version":"2.1.33"}');
  await askFor(200, "?v=2.1.33&os=windows-x86_64&kind=portable");
  await askFor(404);
  await Promise.all(waiting);
  assert.deepEqual(Object.values(await queriesByDay(bucket, new Date().toISOString().slice(0, 7))), [
    { "start|?|?|?": 1, "start|2.1.33|windows-x86_64|portable": 1 },
  ]);
});

test("název počítadla jen z hodnot, které program posílá", () => {
  const name = (q) => countName("start", new URLSearchParams(q), "2.1.33");
  assert.equal(name("v=2.1.32&os=linux-x86_64&kind=deb"), "start|2.1.32|linux-x86_64|deb");
  assert.equal(name("v=2.1.34"), "start|2.1.34|?|?"); // web se nasazuje až po vydání
  assert.equal(name("v=2.2.0&os=beos-x86&kind=a/b"), "start|2.2.0|?|?");
  for (const q of ["", "v=2.1.35", "v=2.2.1", "v=3.0.0", "v=2.1.x", "v=../x"]) assert.equal(name(q), "start|?|?|?");
});

test("dotazy po měsících", async () => {
  const bucket = fakeBucket();
  const on = (m, d) => new Date(Date.UTC(2027, m - 1, d, 12));
  await count(bucket, "x", { folder: "dotazy", now: on(1, 31) });
  await count(bucket, "x", { folder: "dotazy", now: on(2, 1) });
  const now = on(2, 10);
  assert.deepEqual(await queriesByDay(bucket, "2027-01", now), { "2027-01-31": { x: 1 } });
  assert.deepEqual(await queriesByDay(bucket, "2027-02", now), { "2027-02-01": { x: 1 } });
  assert.equal(JSON.parse(bucket.files.get("souhrn/dotazy-2027-01.json").data).until, "2027-01-31");
  for (const m of ["2026-12", "2027-03", "2027-13"]) assert.equal(await queriesByDay(bucket, m, now), null);
});

test("podíly podle zvolených údajů, starší verze se dopočítají z GitHubu", () => {
  const w = "windows-x86_64";
  const days = {
    "2027-01-03": {
      [`start|2.1.9|${w}|portable`]: 10,
      [`start|2.1.10|${w}|setup`]: 60,
      "start|2.1.10|macos-aarch64|app": 10,
      [`half-hourly|2.1.10|${w}|setup`]: 7,
    },
  };
  const ask = (...by) => shares(days, { "2027-01-02": 500, "2027-01-03": 100 }, { "2027-01-03": 2 }, "2026-12-28", by);
  const r = ask("version");
  assert.equal(r.since, "2027-01-03");
  assert.deepEqual(r.rows.map((x) => [x.version ?? "starší", x.starts, x.hours]), [["2.1.10", 70, 3.5], ["2.1.9", 10, 0], ["starší", 20, 0]]);
  assert.deepEqual([r.starts, r.hours], [100, 3.5]);
  assert.deepEqual(ask("system").rows.map((x) => [x.system, x.starts]), [[w, 70], ["macos-aarch64", 10], [undefined, 20]]);
  assert.deepEqual(ask("version", "kind").rows.map((x) => [x.version, x.kind, x.starts]).slice(0, 2), [["2.1.10", "setup", 60], ["2.1.10", "app", 10]]);
  assert.equal(shares({}, {}, {}, "2026-12-28", ["version"]), null);
  assert.deepEqual(months("2026-12-05", "2027-02-01"), ["2027-01", "2027-02"]);
  assert.deepEqual(months("2027-12-05", "2028-01-01"), ["2027-12", "2028-01"]);
});
