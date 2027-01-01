// Soubory ke stažení z úložiště R2 (mají i přes 25 MB, na Cloudflare Pages se nevejdou):
//   /soubory/verze/<název>        instalačky vydaných verzí (stránka Stažení)
//   /soubory/aktualizace/<název>  tytéž soubory pro aktualizace z programu, jen se počítají zvlášť
//   /soubory/ukazky/<název>       ukázkové rodokmeny a knihy
//   /soubory/pocty.json           počty stažení pro statistiky (download-stats.mjs); žádné údaje o lidech
// S parametrem ?kontrola se stažení nepočítá (ověření po nahrání, files-cloudflare.sh).

const UPDATE_PREFIX = "update_"; // stejná předpona jako v .github/scripts/updater-platforms.mjs
const SHARDS = 8;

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

/**
 * Připočte jedno stažení. Zapisuje se jen tehdy, když číslo mezitím nikdo nezměnil (etag je otisk
 * obsahu), jinak znovu. Počet je rozdělený do několika souborů, aby si souběžná stažení nepřekážela.
 */
export async function count(bucket, name) {
  for (let attempt = 0; attempt < 6; attempt++) {
    const key = `pocty/${name}/${Math.floor(Math.random() * SHARDS)}`;
    try {
      const old = await bucket.head(key);
      const n = String(Number(old?.customMetadata?.n ?? 0) + 1);
      const onlyIf = old ? { etagMatches: old.etag } : new Headers({ "If-None-Match": "*" });
      if (await bucket.put(key, n, { customMetadata: { n }, onlyIf })) return true;
    } catch {
      // úložiště odmítá rychlé zápisy do stejného souboru: za chvíli znovu
    }
    await new Promise((r) => setTimeout(r, 200 * (attempt + 1) * Math.random()));
  }
  return false;
}

async function list(bucket, prefix) {
  const all = [];
  let cursor;
  do {
    const page = await bucket.list({ prefix, cursor, include: ["customMetadata"] });
    all.push(...page.objects);
    cursor = page.truncated ? page.cursor : undefined;
  } while (cursor);
  return all;
}

/** [{ n: název, a: kdy se soubor nahrál, c: počet stažení }] */
export async function counts(bucket) {
  const totals = new Map();
  for (const o of await list(bucket, "pocty/")) {
    const name = o.key.split("/")[1];
    totals.set(name, (totals.get(name) ?? 0) + Number(o.customMetadata?.n ?? 0));
  }
  const out = [];
  for (const o of await list(bucket, "verze/")) {
    const name = o.key.slice("verze/".length);
    const a = o.uploaded.toISOString();
    for (const n of [name, UPDATE_PREFIX + name]) if (totals.has(n)) out.push({ n, a, c: totals.get(n) });
  }
  return out;
}

export async function onRequest({ request, env, params, next, waitUntil }) {
  if (request.method !== "GET" && request.method !== "HEAD") {
    return new Response(null, { status: 405, headers: { Allow: "GET, HEAD" } });
  }
  const path = [].concat(params.path ?? []);
  if (path.length === 1 && path[0] === "pocty.json") {
    const cache = globalThis.caches?.default;
    const cacheKey = new Request(new URL("/soubory/pocty.json", request.url));
    const cached = await cache?.match(cacheKey);
    if (cached) return cached;
    const res = Response.json(await counts(env.SOUBORY), { headers: { "Cache-Control": "public, max-age=60" } });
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
