// node --test .github/scripts/files-cloudflare.test.mjs   (vydávání souborů, .github/cloudflare/functions/soubory)
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";

import { onRequest as start } from "../cloudflare/functions/update/latest-start.json.js";
import { count, countsByDay } from "../cloudflare/lib/counts.js";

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
  assert.deepEqual((await counts(bucket)).files.map((f) => [f.n, f.c]), [["A", done.filter(Boolean).length]]);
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
  assert.deepEqual(pocty.files.map((f) => [f.n, f.c]), [["A.exe", 2], ["update_A.exe", 1]]);
});

test("dny se uzavírají do souhrnu a počty zůstanou", async () => {
  const bucket = fakeBucket();
  const at = (d, h = 12) => new Date(Date.UTC(2027, 0, d, h));
  await count(bucket, "A", at(1));
  await count(bucket, "A", at(1));
  await bucket.put("pocty/update_A/3", "4", { customMetadata: { n: "4" } }); // starší zápis bez dne
  await count(bucket, "B", at(2, 23)); // v Praze už 3. ledna
  await count(bucket, "A", at(5));
  const all = { "2027-01-01": { A: 2, update_A: 4 }, "2027-01-03": { B: 1 }, "2027-01-05": { A: 1 } };
  assert.deepEqual(await countsByDay(bucket, at(5)), all);
  const summary = () => JSON.parse(bucket.files.get("souhrn.json").data);
  assert.deepEqual(summary(), { until: "2027-01-03", days: { "2027-01-01": { A: 2, update_A: 4 }, "2027-01-03": { B: 1 } } });
  // uzavřené dny se už znovu nesčítají, otevřené ano
  for (const key of [...bucket.files.keys()]) if (/2027-01-0[13]/.test(key)) bucket.files.delete(key);
  await count(bucket, "A", at(5));
  assert.deepEqual(await countsByDay(bucket, at(5)), { ...all, "2027-01-05": { A: 2 } });
});

test("dotaz programu na novou verzi se vydá i započítá", async () => {
  const bucket = fakeBucket();
  const waiting = [];
  const askFor = (status) =>
    start({
      request: new Request("https://example.org/update/latest-start.json"),
      env: { SOUBORY: bucket },
      next: async () => new Response("{}", { status }),
      waitUntil: (p) => waiting.push(p),
    });
  assert.equal(await (await askFor(200)).text(), "{}");
  await askFor(404);
  await Promise.all(waiting);
  assert.deepEqual(Object.values(await countsByDay(bucket)), [{ start: 1 }]);
});
