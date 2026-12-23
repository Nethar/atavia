// Pořadí oddílů karty osoby ve sloupcích. Pro každý počet sloupců je vlastní rozložení:
// jeden sloupec má navíc místo nad záhlavím (výchozí pro Rodiče a sourozence).

export const SECTIONS = [
  "person", "events", "periods", "details", "notes", "registry", "parents", "unions", "sources", "roles", "media",
] as const;
export type SectionId = (typeof SECTIONS)[number];
/** Oddíly po sloupcích. Pro jeden sloupec: [nad záhlavím, pod záhlavím]. */
export type SectionLayout = SectionId[][];
export type Columns = 1 | 2 | 3;

const FAMILY: SectionId[] = ["parents", "unions", "sources", "roles", "media"];

/** Výchozí rozložení. Bez úprav přímo na kartě jsou v jednom sloupci partneři hned za událostmi. */
export function defaultLayout(columns: Columns, inline = true): SectionLayout {
  if (columns === 3) return [["person", "details", "notes", "registry"], ["events", "periods"], [...FAMILY]];
  if (columns === 2) return [["person", "events", "periods", "details", "notes", "registry"], [...FAMILY]];
  const rest: SectionId[] = ["sources", "roles", "media"];
  return inline
    ? [["parents"], ["person", "events", "periods", "details", "notes", "registry", "unions", ...rest]]
    : [["parents"], ["person", "events", "periods", "unions", "details", "notes", "registry", ...rest]];
}

/** Uložené rozložení doplněné tak, aby v něm byl každý oddíl právě jednou: neznámé a zdvojené
 *  se vynechají, chybějící (oddíl z novější verze) přijdou za svého výchozího předchůdce. */
export function completeLayout(saved: unknown, base: SectionLayout): SectionLayout {
  if (!Array.isArray(saved) || saved.length !== base.length || !saved.every(Array.isArray)) return base;
  const seen = new Set<string>();
  const known = new Set<string>(SECTIONS);
  const layout = saved.map((column: unknown[]) =>
    column.filter((id): id is SectionId => typeof id === "string" && known.has(id) && !seen.has(id) && !!seen.add(id)),
  );
  base.forEach((column, c) =>
    column.forEach((id, i) => {
      if (seen.has(id)) return;
      const before = column[i - 1];
      const at = before ? layout.findIndex((x) => x.includes(before)) : -1;
      if (at >= 0) layout[at].splice(layout[at].indexOf(before) + 1, 0, id);
      else layout[c].unshift(id);
      seen.add(id);
    }),
  );
  return layout;
}

/** Přesune oddíl do sloupce před oddíl `before` (bez něj na konec sloupce). */
export function moveSection(layout: SectionLayout, id: SectionId, column: number, before: SectionId | null): SectionLayout {
  const next = layout.map((list) => list.filter((x) => x !== id));
  const at = before ? next[column].indexOf(before) : -1;
  next[column].splice(at < 0 ? next[column].length : at, 0, id);
  return next;
}
