// Filtry a řazení seznamu v okně Prameny: druh zápisů (N, O, Z), dokumenty, rok a archiv.
import type { SourceInfo, SourceScope } from "./state.svelte";

export type SourceSort = "title" | "years" | "place" | "archive" | "records" | "recent";
export const SOURCE_SORTS: SourceSort[] = ["title", "years", "place", "archive", "records", "recent"];

export interface SourceFilter {
  /** `birth`, `marriage`, `death`, `document`; prázdné = všechno. */
  kinds: string[];
  /** Kniha musí tento rok obsahovat. */
  year: number | null;
  /** Archiv; prázdný = všechny. */
  archive: string;
}

export const noFilter = (): SourceFilter => ({ kinds: [], year: null, archive: "" });
export const isFiltered = (f: SourceFilter) => f.kinds.length > 0 || f.year !== null || !!f.archive;

type Item = Pick<SourceInfo, "id" | "title" | "repository" | "document" | "scope" | "inferred" | "records">;

/** Rozsah pramene; co není vyplněné, doplní se podle zápisů. */
export function scopeOf(s: Pick<Item, "scope" | "inferred">): SourceScope {
  const years = s.scope.from !== null || s.scope.to !== null ? s.scope : s.inferred;
  return {
    kinds: s.scope.kinds.length ? s.scope.kinds : s.inferred.kinds,
    from: years.from,
    to: years.to,
    places: s.scope.places.length ? s.scope.places : s.inferred.places,
    volume: s.scope.volume,
  };
}

export function passes(s: Item, f: SourceFilter): boolean {
  const scope = scopeOf(s);
  if (f.kinds.length && !f.kinds.some((k) => (k === "document" ? !!s.document : !s.document && scope.kinds.includes(k)))) return false;
  if (f.archive && s.repository.trim() !== f.archive) return false;
  if (f.year !== null) {
    const from = scope.from ?? scope.to;
    const to = scope.to ?? scope.from;
    if (from === null || to === null || f.year < from || f.year > to) return false;
  }
  return true;
}

/** Archivy v rodokmenu podle abecedy. */
export function archivesOf(list: Item[], locale: string): string[] {
  return [...new Set(list.map((s) => s.repository.trim()).filter(Boolean))].sort((a, b) => a.localeCompare(b, locale));
}

/** Seřazený seznam; co řazený údaj nemá, je na konci. `recent`: pramen → pořadí použití (0 = poslední). */
export function sortSources<T extends Item>(list: T[], by: SourceSort, locale: string, recent: Map<number, number> = new Map()): T[] {
  const text = (a: string, b: string) => (a && b ? a.localeCompare(b, locale, { numeric: true }) : Number(!a) - Number(!b));
  const number = (a: number | null | undefined, b: number | null | undefined) => (a ?? Infinity) === (b ?? Infinity) ? 0 : (a ?? Infinity) - (b ?? Infinity);
  const title = (a: T, b: T) => text(a.title, b.title);
  const orders: Record<SourceSort, (a: T, b: T) => number> = {
    title,
    years: (a, b) => number(scopeOf(a).from ?? scopeOf(a).to, scopeOf(b).from ?? scopeOf(b).to),
    place: (a, b) => text(scopeOf(a).places[0] ?? "", scopeOf(b).places[0] ?? ""),
    archive: (a, b) => text(a.repository.trim(), b.repository.trim()),
    records: (a, b) => b.records - a.records,
    recent: (a, b) => number(recent.get(a.id), recent.get(b.id)),
  };
  return [...list].sort((a, b) => orders[by](a, b) || title(a, b));
}

/** Archiv ve filtru po změně pramenů: přejmenovaný se vybere pod novým názvem, zmizelý filtr zruší. */
export function followArchive(archive: string, archives: string[], renamed: { from: string; to: string } | null = null): string {
  if (!archive || archives.includes(archive)) return archive;
  return renamed?.from === archive && archives.includes(renamed.to) ? renamed.to : "";
}
