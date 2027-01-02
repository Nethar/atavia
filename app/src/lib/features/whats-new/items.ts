// Velké novinky, které program sám ukáže po aktualizaci. Jen to největší, co vybral správce
// při vydání; všechno ostatní je v seznamu změn na webu.
//
// Nová novinka (vždy nahoru):
//   { id: "coverage", version: "next", help: "pokryti" },
// - texty (název a jedna až dvě věty) patří pod stejným `id` do texts.ts, ve všech jazycích,
// - obrázek je img/<id>.webp, 1200 × 600, smyšlená rodina, co nejmíň nápisů,
// - `help` je kotva stránky nápovědy pro odkaz Podrobnosti na webu,
// - "next" přepíše na číslo verze workflow Vydání (.github/scripts/version.mjs).
// Novinek je nejvýš MAX_NEWS: s další se nejstarší smaže i s texty a obrázkem.

export interface NewsItem {
  id: string;
  /** Verze, ve které novinka vyšla; „next“ = vyjde v příští. */
  version: string;
  /** Kotva v nápovědě na webu. */
  help: string;
}

export const MAX_NEWS = 10;

export const news: NewsItem[] = [
  { id: "search", version: "2.1.33", help: "hledani" },
  { id: "gallery", version: "2.1.32", help: "prehled-souboru" },
  { id: "print", version: "2.1.32", help: "tisk" },
  { id: "coverage", version: "2.1.30", help: "pokryti-predku" },
  { id: "sidebar", version: "2.1.30", help: "levy-pruh" },
  { id: "evidence", version: "2.1.30", help: "co-je-dolozene" },
];
