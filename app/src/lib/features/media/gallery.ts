// Galerie v okně Fotky a soubory: kdo na snímku je, hledání i podle osoby a skupiny podle let.
import { fold } from "../../peopleList.ts";
import { yearNumber } from "../../util.ts";
import type { MediaItem } from "./api";

/** Osoba u fotky: jméno, jak se ukazuje, a všechna jména k hledání (bez diakritiky, i rodné příjmení). */
export interface MediaPerson {
  id: number;
  name: string;
  search: string;
}

export type GalleryItem = Pick<MediaItem, "id" | "title" | "year" | "comment" | "linked_path">;

export interface Entry<T extends GalleryItem = MediaItem> {
  m: T;
  persons: MediaPerson[];
  /** Rok fotky; bez něj rok události, u které je snímkem. */
  year: number | null;
  /** Roky k hledání podle rozmezí: z údaje u fotky (i „1950–1955“), jinak roky událostí. */
  years: [number, number][];
  /** Název, rok, komentář, cesta a údaje událostí k hledání. */
  text: string;
}

/** Událost, u které je soubor snímkem; `label` = její název, i s dalšími slovy, kterými ji lidé hledají. */
export interface MediaEvent {
  label: string;
  year: number | null;
  place: string;
}

export function entryOf<T extends GalleryItem>(m: T, persons: MediaPerson[], eventYear: number | null, events: MediaEvent[] = []): Entry<T> {
  const from = yearNumber(m.year);
  const own = [...m.year.matchAll(/\d{4}/g)].map((y) => Number(y[0]));
  return {
    m,
    persons,
    year: from ?? eventYear,
    years: from !== null ? [[from, Math.max(from, yearNumber(m.year, 9) ?? from, ...own)]] : events.flatMap((e): [number, number][] => (e.year === null ? [] : [[e.year, e.year]])),
    text: fold([m.title, m.year, m.comment, m.linked_path ?? "", ...events.flatMap((e) => [e.label, e.year ?? "", e.place])].join(" ")),
  };
}

/** Rozmezí let z hledání; `raw` je zapsané tak, jak by stálo v názvu. */
export interface YearRange {
  from: number;
  to: number;
  raw: string;
}

/**
 * Rozdělí hledání na slova a rozmezí let: „1950–1960“, „1950-60“, „1950–“ (a později), „–1960“ (a dříve).
 * Nedopsaný konec („1950-19“) zatím platí jako „a později“, aby výsledky při psaní nemizely.
 */
export function parseQuery(query: string): { text: string; ranges: YearRange[] } {
  const ranges: YearRange[] = [];
  const text = query.replace(/(^|\s)(?:(\d{3,4})\s*[-–—]\s*(\d{1,4})|(\d{3,4})[-–—]|[-–—](\d{3,4}))(?=\s|$)/g, (all, _, a, b, since, until) => {
    let from = Number(a ?? since ?? 0);
    let to = Number(b ?? until ?? Infinity);
    if (b?.length === 2) to += Math.floor(from / 100) * 100;
    if (b?.length === 4 && to < from) [from, to] = [to, from];
    if (to < from) to = Infinity;
    ranges.push({ from, to, raw: dashes(all) });
    return " ";
  });
  return { text, ranges };
}

const dashes = (s: string) => s.replace(/\s*[–—-]\s*/g, "-").trim();

/**
 * Soubory, které mají všechna hledaná slova v údajích nebo u jedné osoby. Teprve když takový není,
 * smí být slova u různých osob: „jan horák“ nemá najít fotku Jana Nováka s Petrem Horákem,
 * ale „josef anna“ jejich společnou fotku ano.
 */
export function findMedia<E extends Entry<GalleryItem>>(all: E[], words: string[], ranges: YearRange[] = []): E[] {
  if (ranges.length)
    all = all.filter((e) => ranges.every((r) => e.years.some(([from, to]) => from <= r.to && to >= r.from) || dashes(e.text).includes(r.raw)));
  if (!words.length) return all;
  const among = (...texts: string[]) => words.every((w) => texts.some((x) => x.includes(w)));
  const exact = all.filter((e) => among(e.text) || e.persons.some((p) => among(e.text, p.search)));
  return exact.length ? exact : all.filter((e) => among(e.text, ...e.persons.map((p) => p.search)));
}

/** Jen soubory jedné osoby; u snímku s víc než dvěma lidmi je první, aby její jméno bylo vidět. */
export function ofPerson<E extends Entry<GalleryItem>>(all: E[], id: number): E[] {
  return all.flatMap((e) => {
    const own = e.persons.find((p) => p.id === id);
    if (!own) return [];
    return [e.persons.length > 2 ? { ...e, persons: [own, ...e.persons.filter((p) => p !== own)] } : e];
  });
}

/** Osoby tak, že hledaná je první (u fotky s mnoha lidmi se ukáže jen jedno jméno). */
export function personsFirst(persons: MediaPerson[], words: string[]): MediaPerson[] {
  const hits = (p: MediaPerson) => words.filter((w) => p.search.includes(w)).length;
  return words.length ? [...persons].sort((a, b) => hits(b) - hits(a)) : persons;
}

/** Skupina let: od roku včetně do roku, který už do ní nepatří; bez obojího = bez roku. */
export interface YearGroup<E> {
  from: number | null;
  to: number | null;
  items: E[];
}

/** Od kolika souborů se roky dělí podrobněji, po půlstoletích už od roku 1700. */
export const FINE_FROM = 60;

/** Soubory podle let od nejstarších, na konci bez roku. `total` = kolik jich je bez hledání a výběru, aby se dělení při psaní neměnilo. */
export function yearGroups<E extends Entry<GalleryItem>>(list: E[], total: number, locale: string): YearGroup<E>[] {
  const limits = total >= FINE_FROM ? [1700, 1750, 1800, 1850, 1900, 1950, 2000] : [1900, 1950];
  const collator = new Intl.Collator(locale, { numeric: true });
  const groups = new Map<number, E[]>();
  for (const e of list) {
    const key = e.year === null ? limits.length + 1 : limits.filter((y) => e.year! >= y).length;
    const group = groups.get(key);
    if (group) group.push(e);
    else groups.set(key, [e]);
  }
  return [...groups]
    .sort(([a], [b]) => a - b)
    .map(([key, items]) => ({
      from: limits[key - 1] !== undefined && key <= limits.length ? limits[key - 1] : null,
      to: limits[key] ?? null,
      items: items.sort(
        (a, b) => (a.year ?? 0) - (b.year ?? 0) || Number(!a.m.title) - Number(!b.m.title) || collator.compare(a.m.title, b.m.title) || a.m.id - b.m.id,
      ),
    }));
}
