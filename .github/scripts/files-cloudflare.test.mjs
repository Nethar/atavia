// node --test .github/scripts/files-cloudflare.test.mjs   (vydávání souborů, .github/cloudflare/functions/soubory)
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

// funkce nemá package.json s "type": "module", proto se načte jako text
const source = readFileSync(new URL("../cloudflare/functions/soubory/[[path]].js", import.meta.url), "utf8");
const { count, counts, onRequest, parseRange, resolve } = await import(
  `data:text/javascript;base64,${Buffer.from(source).toString("base64")}`
);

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
      return { ...f, body: range ? f.data.slice(range.offset, range.offset + range.length) : f.data };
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
