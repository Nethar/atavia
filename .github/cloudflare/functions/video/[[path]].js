// Videa na webu po částech (odpověď 206). Cloudflare Pages u souborů hlavičku Range
// nezná a pošle vždy celý soubor, Safari pak video nepřehraje.
export async function onRequestGet({ request, env }) {
  const range = request.headers.get("Range");
  const headers = new Headers(request.headers);
  headers.delete("Range");
  // bez podmíněných hlaviček, jinak by místo souboru mohla přijít odpověď 304 bez obsahu
  if (range) for (const h of ["If-None-Match", "If-Modified-Since", "If-Range"]) headers.delete(h);
  const whole = await env.ASSETS.fetch(new Request(request.url, { headers }));
  const out = new Headers(whole.headers);
  out.set("Accept-Ranges", "bytes");
  const m = /^bytes=(\d*)-(\d*)$/.exec(range ?? "");
  if (whole.status !== 200 || !m || (!m[1] && !m[2])) {
    return new Response(whole.body, { status: whole.status, headers: out });
  }
  const data = await whole.arrayBuffer();
  const size = data.byteLength;
  // „bytes=-500“ je posledních 500 bajtů
  const from = m[1] ? Number(m[1]) : Math.max(0, size - Number(m[2]));
  const to = m[1] && m[2] ? Math.min(Number(m[2]), size - 1) : size - 1;
  if (from > to) {
    return new Response(null, { status: 416, headers: { "Content-Range": `bytes */${size}` } });
  }
  out.set("Content-Range", `bytes ${from}-${to}/${size}`);
  out.set("Content-Length", String(to - from + 1));
  return new Response(data.slice(from, to + 1), { status: 206, headers: out });
}
