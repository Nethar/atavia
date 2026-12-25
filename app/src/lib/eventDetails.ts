import type { EventData, EventDetail } from "./types";

// Údaje u události (kmotr, oddávající, svědek …) mají pevné pořadí bez ohledu na to, kdy je
// uživatel přidal. Stejné pořadí má jádro (`DETAIL_ORDER` v card.rs).
export const DETAIL_ORDER = ["midwife", "godparent", "cause", "last_rites", "officiant", "witness", "witnesses"];

const rank = (kind: string) => {
  const i = DETAIL_ORDER.indexOf(kind);
  return i < 0 ? DETAIL_ORDER.length : i;
};

/** Kam nový údaj patří: za poslední téhož druhu, jinak za druhy, které jsou před ním. */
export function detailPlace(details: { kind: string }[], kind: string): number {
  return details.reduce((at, d, i) => (rank(d.kind) <= rank(kind) ? i + 1 : at), 0);
}

// Políčka připravená předem podle toho, co v matričním zápisu bývá: ke křtu dva kmotři, ke sňatku
// dva svědci, k úmrtí příčina a k narození rovnou křest. Prázdná se neukládají a nejsou změnou k uložení.
// Vypnout je jde v Nastavení → Karta osoby (`preparedFields` v card-edit/prefs.svelte.ts).
const DETAILS: Record<string, { kind: string; count: number }> = {
  baptism: { kind: "godparent", count: 2 },
  marriage: { kind: "witness", count: 2 },
  death: { kind: "cause", count: 1 },
};

const filled = (s: string | undefined) => !!s?.trim();
const filledDetail = (d: EventDetail) => filled(d.value) || !!d.person;

export const filledDetails = (e: EventData): EventDetail[] => e.details.filter(filledDetail);

/** Nová událost bez jakéhokoli údaje (jádro ji neuloží). */
export function isBlank(e: EventData): boolean {
  return e.id === null && !filled(e.date) && !filled(e.place) && !filled(e.description) && !filledDetails(e).length && !e.citations?.length;
}

/** Události bez prázdných řádků, tedy to, co se opravdu uloží. */
export function withoutBlanks(events: EventData[]): EventData[] {
  return events.filter((e) => !isBlank(e)).map((e) => ({ ...e, details: filledDetails(e) }));
}

/** Doplní u události prázdná políčka do obvyklého počtu (dva kmotři, dva svědci, příčina úmrtí). */
export function prepareDetails<T extends EventData>(e: T): T {
  const want = DETAILS[e.kind];
  // svědci zapsaní jedním textem (z Ancestry 1): další políčka by jen mátla
  if (!want || e.details.some((d) => d.kind === "witnesses" && filledDetail(d))) return e;
  const details = [...e.details];
  for (let n = details.filter((d) => d.kind === want.kind).length; n < want.count; n++) {
    details.splice(detailPlace(details, want.kind), 0, { kind: want.kind, value: "" });
  }
  return { ...e, details };
}

/** Připraví události formuláře: za narození bez křtu přidá prázdný křest (`blank`) a doplní políčka. */
export function prepareEvents(events: EventData[], blank: (kind: string) => EventData): EventData[] {
  const out = events.map(prepareDetails);
  const birth = out.findLastIndex((e) => e.kind === "birth");
  if (birth >= 0 && !out.some((e) => e.kind === "baptism")) out.splice(birth + 1, 0, prepareDetails(blank("baptism")));
  return out;
}

const text = (list: EventDetail[]) => JSON.stringify(list.filter(filledDetail).map((d) => [d.kind, d.value.trim(), d.person ?? null]));

/** Znovu načtené události (po uložení): liší-li se údaje jen prázdnými políčky, zůstanou rozložené
 *  jako ve formuláři, aby jméno zapsané do druhého políčka neskočilo do prvního. */
export function keepDetailRows(fresh: EventData[], shown: EventData[]): EventData[] {
  return fresh.map((f) => {
    const same = shown.find((s) => s.id !== null && s.id === f.id) ?? shown.find((s) => s.id === null && s.kind.trim() === f.kind);
    return same && text(same.details) === text(f.details) ? { ...f, details: same.details.map((d) => ({ ...d })) } : f;
  });
}

/** Do načtených řádků vrátí na jejich místo prázdné řádky z formuláře, které v nich nejsou: uložení
 *  předchozí změny může doběhnout až po přidání řádku a ten by jinak zmizel uživateli pod rukama. */
export function keepBlankRows<T>(fresh: T[], shown: T[], blank: (row: T, i: number) => boolean, same: (a: T, b: T) => boolean): T[] {
  const spare = fresh.filter(blank);
  const rows = [...fresh];
  shown.forEach((row, i) => {
    if (!blank(row, i)) return;
    const there = spare.findIndex((s) => same(s, row));
    if (there >= 0) spare.splice(there, 1);
    else rows.splice(i, 0, row);
  });
  return rows;
}

/** Totéž pro události. Druhy `single` může mít osoba jen jednou, prázdná se k vyplněné nevrací. */
export function keepBlankEvents(fresh: EventData[], shown: EventData[], single: readonly string[]): EventData[] {
  const only = new Set(fresh.filter((e) => single.includes(e.kind) && !isBlank(e)).map((e) => e.kind));
  return keepBlankRows(fresh, shown, (e) => isBlank(e) && !only.has(e.kind), (a, b) => a.kind === b.kind);
}

/** U povolání a vzdělání je první řádek popisu hlavní údaj („kovář“), další řádky jsou poznámka
 *  (stejně se zapisují do GEDCOM). */
export function headLine(description: string): string {
  return description.split("\n", 1)[0];
}

export function noteLines(description: string): string {
  return description.slice(headLine(description).length + 1);
}

/** Zalomení zůstane i za prázdnou poznámkou, aby políčko nezmizelo pod kurzorem; uložení ho ořízne. */
export function withHead(description: string, head: string): string {
  return description.includes("\n") ? `${head}\n${noteLines(description)}` : head;
}

export function withNote(description: string, note: string): string {
  return `${headLine(description)}\n${note}`;
}
