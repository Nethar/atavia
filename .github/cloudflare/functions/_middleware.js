// Web má jednu adresu: atavia.cz. Dřívější atavia.nethar.cz a www.atavia.cz na ni přesměrují
// stejnou stránku (kotvu za # si prohlížeč přenese sám), takže odkazy ze starších verzí programu,
// z vytvořených webů a z e-mailů platí dál.
// Aktualizace a soubory ke stažení zůstávají i na staré adrese bez přesměrování, chodí si pro ně starší verze.
// Které cesty sem vůbec přijdou, určuje site/_routes.json (obrázky, styly a nepočítané soubory
// aktualizací ne, šetří to denní limit).

const SITE = "atavia.cz";
const OLD = new Set(["atavia.nethar.cz", "www.atavia.cz"]);

/** Nová adresa, na kterou se má požadavek přesměrovat; null = vyřídí se tady. */
export function target(address) {
  const url = new URL(address);
  if (!OLD.has(url.hostname) || /^\/(update|soubory)\//.test(url.pathname)) return null;
  url.protocol = "https:";
  url.host = SITE;
  return url.href;
}

export function onRequest({ request, next }) {
  const to = target(request.url);
  if (!to) return next();
  // jen hodina v paměti prohlížeče, ať jde přesměrování případně vrátit
  return new Response(null, { status: 301, headers: { Location: to, "Cache-Control": "public, max-age=3600" } });
}
