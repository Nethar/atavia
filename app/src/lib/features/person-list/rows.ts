// Seznam osob: hledání v zobrazených sloupcích a řazení klepnutím na záhlaví.
import { fold } from "../../peopleList.ts";
import { hasAllWords } from "../../wordMatch.ts";

export interface ListPerson {
  id: number;
  name: string;
  sex: string;
  ident: string;
  birth: string;
  /** Klíč pro řazení podle data, `null` = datum není. */
  birth_sort: number | null;
  birth_place: string;
  death: string;
  death_sort: number | null;
  death_place: string;
  residence: string;
  education: string;
  occupation: string;
}
export interface ListGroup {
  label: string;
  generation: number | null;
  persons: ListPerson[];
}

export const COLUMN_KEYS = ["ident", "birth", "birth_place", "death", "death_place", "residence", "education", "occupation"] as const;
export type ColumnKey = (typeof COLUMN_KEYS)[number];
export type View = "generations" | "all";
export interface ListSort {
  by: ColumnKey | "name";
  desc: boolean;
}
export interface ListPrefs {
  view: View;
  sort: ListSort;
  columns: ColumnKey[];
}

/** Uložená volba okna; dřívější volba „abecedně“ nebo „chronologicky“ se převede na řazení všech osob. */
export function parsePrefs(text: string | null): ListPrefs {
  let saved: { view?: unknown; order?: unknown; sort?: Partial<ListSort> | null; columns?: unknown } = {};
  try {
    saved = JSON.parse(text ?? "{}") ?? {};
  } catch {
    // poškozená volba = výchozí
  }
  const columns = Array.isArray(saved.columns)
    ? COLUMN_KEYS.filter((k) => (saved.columns as unknown[]).includes(k))
    : (["birth", "birth_place", "death", "death_place"] as ColumnKey[]);
  const old = saved.order === "alphabetical" || saved.order === "chronological";
  const by = saved.sort?.by ?? (saved.order === "chronological" ? "birth" : "name");
  const sort: ListSort = by !== "name" && COLUMN_KEYS.includes(by) ? { by, desc: saved.sort?.desc === true } : { by: "name", desc: by === "name" && saved.sort?.desc === true };
  return { view: saved.view === "all" || (saved.view === undefined && old) ? "all" : "generations", sort, columns };
}

/** První klepnutí na sloupec řadí vzestupně, další směr otočí. */
export const nextSort = (now: ListSort, by: ListSort["by"]): ListSort => ({ by, desc: now.by === by && !now.desc });

/** Seřazené osoby (`persons` přicházejí z jádra podle abecedy); kdo řazený údaj nemá, je na konci v obou směrech. */
export function sortPersons(persons: ListPerson[], sort: ListSort, locale: string): ListPerson[] {
  if (sort.by === "name") return sort.desc ? [...persons].reverse() : persons;
  const by = sort.by;
  const sign = sort.desc ? -1 : 1;
  const collator = new Intl.Collator(locale, { numeric: true });
  const value = (p: ListPerson) => (by === "birth" ? p.birth_sort : by === "death" ? p.death_sort : p[by].trim() || null);
  // řazení je stálé, takže stejné údaje zůstanou podle abecedy
  return persons
    .map((p) => ({ p, v: value(p) }))
    .sort((a, b) => {
      if (a.v === null || b.v === null) return Number(a.v === null) - Number(b.v === null);
      return sign * (typeof a.v === "number" && typeof b.v === "number" ? a.v - b.v : collator.compare(String(a.v), String(b.v)));
    })
    .map(({ p }) => p);
}

/** Hledání ve jménech a v zobrazených sloupcích; upravené texty se připraví jednou pro všechna hledání. */
export function searcher(persons: ListPerson[], columns: ColumnKey[]): (p: ListPerson, words: string[]) => boolean {
  const isDate = (k: ColumnKey) => k === "birth" || k === "death";
  const join = (p: ListPerson, keys: ColumnKey[]) => fold(keys.map((k) => p[k]).join("\n"));
  const names = columns.filter((k) => k === "ident");
  const places = columns.filter((k) => k !== "ident" && !isDate(k));
  const dates = columns.filter(isDate);
  const texts = new Map(persons.map((p) => [p.id, [`${fold(p.name)}\n${join(p, names)}`, join(p, places), join(p, dates)] as const]));
  return (p, words) => {
    const t = texts.get(p.id);
    return !words.length || (!!t && hasAllWords(words, t[0], t[1], t[2]));
  };
}
