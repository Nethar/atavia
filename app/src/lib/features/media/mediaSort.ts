// Řazení seznamu v okně Fotky a soubory klepnutím na záhlaví sloupce.
import type { MediaItem } from "./api";

export type MediaColumn = "title" | "year" | "kind" | "size" | "usage";
export const MEDIA_COLUMNS: MediaColumn[] = ["title", "year", "kind", "size", "usage"];

export interface MediaSort {
  by: MediaColumn;
  desc: boolean;
}

type Item = Pick<MediaItem, "id" | "title" | "year" | "kind" | "size" | "persons" | "portraits" | "citations">;

/** První klepnutí na sloupec: texty a roky vzestupně, velikost a použití od největšího. Další klepnutí směr otočí. */
export function nextSort(now: MediaSort, by: MediaColumn): MediaSort {
  return { by, desc: now.by === by ? !now.desc : by === "size" || by === "usage" };
}

/** Uložená volba („size desc“); neznámá = podle názvu. */
export function parseSort(text: string | null): MediaSort {
  const [by, direction] = (text ?? "").split(" ");
  return MEDIA_COLUMNS.includes(by as MediaColumn) ? { by: by as MediaColumn, desc: direction === "desc" } : { by: "title", desc: false };
}

/** První letopočet v poli Rok („1920“, „asi 1920“, „1920–1925“). */
function yearOf(text: string): number | null {
  const found = text.match(/\d{3,4}/);
  return found ? Number(found[0]) : null;
}

/** Seřazený seznam; co řazený údaj nemá, je na konci v obou směrech. */
export function sortMedia<T extends Item>(list: T[], sort: MediaSort, locale: string, kindName: (kind: string) => string): T[] {
  const collator = new Intl.Collator(locale, { numeric: true });
  const values: Record<MediaColumn, (m: T) => string | number | null> = {
    title: (m) => m.title || null,
    year: (m) => yearOf(m.year),
    kind: (m) => kindName(m.kind),
    size: (m) => m.size,
    usage: (m) => m.persons + m.portraits + m.citations,
  };
  const compare = (a: string | number | null, b: string | number | null, sign: number) => {
    if (a === null || b === null) return Number(a === null) - Number(b === null);
    return sign * (typeof a === "number" && typeof b === "number" ? a - b : collator.compare(String(a), String(b)));
  };
  const value = values[sort.by];
  return [...list].sort(
    (a, b) =>
      compare(value(a), value(b), sort.desc ? -1 : 1) ||
      compare(values.title(a), values.title(b), 1) ||
      compare(values.year(a), values.year(b), 1) ||
      a.id - b.id,
  );
}
