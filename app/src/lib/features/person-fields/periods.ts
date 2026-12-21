// Bydliště, vzdělání a zaměstnání mají jedno datum (jako v GEDCOM: „1860“), nebo období
// „od – do“. Tady je rozdělení období na „od“ a „do“
// a práce s pořadím a hlavní položkou v seznamu událostí osoby.
import type { EventData } from "../../types";

/** Druhy událostí, které se na kartě upravují jako seznam období. */
export const PERIOD_KINDS = ["residence", "education", "occupation"] as const;

/** Hlavní text řádku: u bydliště místo, jinak popis. */
export const MAIN_FIELD: Record<string, "place" | "description"> = {
  residence: "place",
  education: "description",
  occupation: "description",
};

export interface Period {
  from: string;
  to: string;
}

/** Rozdělí zapsané období na „od“ a „do“ (od X do Y, od X, do Y, X – Y). */
export function splitPeriod(text: string): Period {
  const t = text.trim();
  if (!t) return { from: "", to: "" };
  let m = /^(?:od|from)\s+(.*?)\s+(?:do|to)\s+(.*)$/i.exec(t);
  if (m) return { from: m[1], to: m[2] };
  m = /^(?:od|from)\s+(.*)$/i.exec(t);
  if (m) return { from: m[1], to: "" };
  m = /^(?:do|to)\s+(.*)$/i.exec(t);
  if (m) return { from: "", to: m[1] };
  m = /^(.*?)\s+[–—-]\s+(.*)$/.exec(t);
  if (m) return { from: m[1], to: m[2] };
  // jedno datum (např. „1950“ nebo „okolo 1900“) zůstane v poli „od“
  return { from: t, to: "" };
}

/** Je zapsané datum období (od, do, nebo od – do)? Jedno datum („1860“, „okolo 1900“) není. */
export function isPeriod(text: string): boolean {
  const p = splitPeriod(text);
  return p.to !== "" || p.from !== text.trim();
}

/** Složí období zpět do textu, který jádro pozná jako období. */
export function joinPeriod(from: string, to: string): string {
  const f = from.trim();
  const t = to.trim();
  if (f && t) return `${f} – ${t}`;
  if (f) return /^\d/.test(f) ? `od ${f}` : f;
  if (t) return `do ${t}`;
  return "";
}

/** Indexy událostí daného druhu v pořadí seznamu. */
export function indexesOf(events: EventData[], kind: string): number[] {
  return events.flatMap((e, i) => (e.kind === kind ? [i] : []));
}

/** Index hlavní položky: označená, jinak první v pořadí. */
export function primaryIndex(events: EventData[], kind: string): number | null {
  const list = indexesOf(events, kind);
  return list.find((i) => events[i].primary) ?? list[0] ?? null;
}

/** Označí položku jako hlavní (ostatní stejného druhu přestanou být hlavní). */
export function markPrimary(events: EventData[], index: number): void {
  const kind = events[index].kind;
  for (const i of indexesOf(events, kind)) events[i].primary = i === index;
}

/** Posune položku o jedno místo mezi položkami stejného druhu. */
export function move(events: EventData[], index: number, step: -1 | 1): number {
  const list = indexesOf(events, events[index].kind);
  const pos = list.indexOf(index);
  const other = list[pos + step];
  if (other === undefined) return index;
  [events[index], events[other]] = [events[other], events[index]];
  return other;
}
