// Soubory ke stažení z úložiště R2 (mají i přes 25 MB, na Cloudflare Pages se nevejdou):
//   /soubory/verze/<název>        instalačky vydaných verzí (stránka Stažení)
//   /soubory/aktualizace/<název>  tytéž soubory pro aktualizace z programu, jen se počítají zvlášť
//   /soubory/ukazky/<název>       ukázkové rodokmeny a knihy
//   /soubory/pocty.json           počty stažení pro statistiky (download-stats.mjs); žádné údaje o lidech
//   /soubory/dotazy-2027-01.json  dotazy programu na novou verzi po dnech v měsíci (statistiky.js)
// S parametrem ?kontrola se stažení nepočítá (ověření po nahrání, files-cloudflare.sh).

import { count, downloadsByDay, list, queriesByDay } from "../../lib/counts.js";

const UPDATE_PREFIX = "update_"; // stejná předpona jako v .github/scripts/updater-platforms.mjs

const TYPES = { pdf: "application/pdf", zip: "application/zip", gz: "application/gzip" };

/** Soubor v úložišti a název, pod kterým se počítá (null = nepočítá se); jiná cesta = null. */
export function resolve(path) {
  const [folder, name, ...rest] = path;
  if (rest.length || !/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(name ?? "")) return null;
  if (folder === "verze") return { key: `verze/${name}`, name, count: name };
  if (folder === "aktualizace") return { key: `verze/${name}`, name, count: UPDATE_PREFIX + name };
  if (folder === "ukazky") return { key: `ukazky/${name}`, name, count: null };
  return null;
}

/** Část souboru, kterou chce hlavička Range: { offset, length }, null = celý soubor, "bad" = mimo soubor. */
export function parseRange(header, size) {
  const m = /^bytes=(\d*)-(\d*)$/.exec(header ?? "");
  if (!m || (!m[1] && !m[2])) return null;
  // „bytes=-500“ je posledních 500 bajtů
  const from = m[1] ? Number(m[1]) : Math.max(0, size - Number(m[2]));
  const to = m[1] && m[2] ? Math.min(Number(m[2]), size - 1) : size - 1;
  return from > to ? "bad" : { offset: from, length: to - from + 1 };
}

/** [{ n: název, a: kdy se soubor nahrál, c: počet stažení }] souborů, které v úložišti jsou. */
export async function counts(bucket, now) {
  const totals = {};
  for (const day of Object.values(await downloadsByDay(bucket, now))) {
    for (const [n, c] of Object.entries(day)) totals[n] = (totals[n] ?? 0) + c;
  }
  const files = [];
  for (const o of await list(bucket, "verze/")) {
    const name = o.key.slice("verze/".length);
    const a = o.uploaded.toISOString();
    for (const n of [name, UPDATE_PREFIX + name]) if (totals[n]) files.push({ n, a, c: totals[n] });
  }
  return files;
}

export async function onRequest({ request, env, params, next, waitUntil }) {
  if (request.method !== "GET" && request.method !== "HEAD") {
    return new Response(null, { status: 405, headers: { Allow: "GET, HEAD" } });
  }
  const path = [].concat(params.path ?? []);
  const month = /^dotazy-(\d{4}-\d{2})\.json$/.exec(path[0])?.[1];
  if (path.length === 1 && (month || path[0] === "pocty.json")) {
    const cache = globalThis.caches?.default;
    const cacheKey = new Request(new URL(`/soubory/${path[0]}`, request.url));
    const cached = await cache?.match(cacheKey);
    if (cached) return cached;
    const data = month ? await queriesByDay(env.SOUBORY, month) : await counts(env.SOUBORY);
    if (!data) return next();
    const res = Response.json(data, { headers: { "Cache-Control": "public, max-age=60" } });
    if (cache) waitUntil(cache.put(cacheKey, res.clone()));
    return res;
  }
  const file = resolve(path);
  const info = file && (await env.SOUBORY.head(file.key));
  if (!info) return next(); // stránka 404 webu

  const headers = new Headers({
    "Content-Type": TYPES[file.name.split(".").pop()] ?? "application/octet-stream",
    "Content-Disposition": `attachment; filename="${file.name}"`,
    "Accept-Ranges": "bytes",
    ETag: info.httpEtag,
    "Last-Modified": info.uploaded.toUTCString(),
    "Cache-Control": "public, max-age=300",
    "X-Robots-Tag": "noindex",
  });
  // pokračování přerušeného stažení jen u téhož souboru
  const ifRange = request.headers.get("If-Range");
  const range = ifRange && ifRange !== info.httpEtag ? null : parseRange(request.headers.get("Range"), info.size);
  if (range === "bad") {
    return new Response(null, { status: 416, headers: { "Content-Range": `bytes */${info.size}` } });
  }
  const length = range ? range.length : info.size;
  headers.set("Content-Length", String(length));
  if (range) headers.set("Content-Range", `bytes ${range.offset}-${range.offset + length - 1}/${info.size}`);
  const status = range ? 206 : 200;
  if (request.method === "HEAD") return new Response(null, { status, headers });

  const object = await env.SOUBORY.get(file.key, range ? { range } : undefined);
  if (!object) return next();
  const fromStart = !range || range.offset === 0;
  if (file.count && fromStart && !new URL(request.url).searchParams.has("kontrola")) {
    waitUntil(count(env.SOUBORY, file.count));
  }
  return new Response(object.body, { status, headers });
}
