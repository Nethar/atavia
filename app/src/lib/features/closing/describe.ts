// Co se na osobě změnilo a ještě není uložené, po řádcích pro uživatele: „Příjmení: Novák → Nowak“.
// Popisky přicházejí zvenku, aby šel popis zkoušet bez okna.
import type { EventData, PersonData } from "$lib/types";

export interface Labels {
  given: string;
  surname: string;
  birthSurname: string;
  prefix: string;
  suffix: string;
  otherName: string;
  sex: string;
  living: string;
  locked: string;
  notes: string;
  place: string;
  description: string;
  event: (kind: string) => string;
  attribute: (kind: string) => string;
  /** Změna, kterou řádky výš nepopisují (portrét, skupiny, prameny …). */
  other: string;
  more: (n: number) => string;
}

const MAX_LINES = 6;
const MAX_TEXT = 60;

const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

function short(s: string | undefined): string {
  const text = (s ?? "").replace(/\s+/g, " ").trim();
  if (!text) return "–";
  const chars = [...text];
  return chars.length > MAX_TEXT ? `${chars.slice(0, MAX_TEXT).join("")}…` : text;
}

/** Dvojice událostí před změnou a po ní; nová nebo smazaná má jednu stranu prázdnou. */
function eventPairs(before: EventData[], after: EventData[]): [EventData | undefined, EventData | undefined][] {
  const left = [...before];
  const pairs = after.map((e): [EventData | undefined, EventData] => {
    let i = e.id === null ? -1 : left.findIndex((o) => o.id === e.id);
    // právě založená událost: na kartě ještě nemusí mít číslo
    if (i < 0) i = left.findIndex((o) => o.kind === e.kind && (o.id === null || e.id === null));
    return [i < 0 ? undefined : left.splice(i, 1)[0], e];
  });
  return [...pairs, ...left.map((o): [EventData, undefined] => [o, undefined])];
}

export function describeChanges(before: PersonData, after: PersonData, l: Labels): string[] {
  const lines: string[] = [];
  const change = (label: string, a: string | undefined, b: string | undefined) => {
    if ((a ?? "").trim() !== (b ?? "").trim()) lines.push(`${label}: ${short(a)} → ${short(b)}`);
  };

  for (let i = 0; i < Math.max(before.names.length, after.names.length); i++) {
    const [a, b] = [before.names[i], after.names[i]];
    if (same(a, b)) continue;
    const kind = (b ?? a).kind;
    const at = lines.length;
    if (i === 0) {
      change(l.given, a?.given, b?.given);
      change(l.surname, a?.surname, b?.surname);
      change(l.prefix, a?.prefix_title, b?.prefix_title);
      change(l.suffix, a?.suffix_title, b?.suffix_title);
    } else {
      const text = (n: typeof a) => [n?.given, n?.surname].filter(Boolean).join(" ");
      change(kind === "Birth" ? l.birthSurname : l.otherName, text(a), text(b));
    }
    if (lines.length === at) lines.push(l.otherName);
  }
  if (before.sex !== after.sex) lines.push(l.sex);
  if (before.living !== after.living) lines.push(l.living);
  if (before.locked !== after.locked) lines.push(l.locked);

  for (const [a, b] of eventPairs(before.events, after.events)) {
    if (same(a, b)) continue;
    const label = l.event((b ?? a)!.kind);
    const at = lines.length;
    change(label, a?.date, b?.date);
    change(`${label}, ${l.place}`, a?.place, b?.place);
    change(`${label}, ${l.description}`, a?.description, b?.description);
    if (lines.length === at) lines.push(label);
  }

  const kinds = [...new Set([...before.attributes, ...after.attributes].map((a) => a.kind))];
  for (const kind of kinds) {
    const text = (d: PersonData) => d.attributes.filter((a) => a.kind === kind).map((a) => a.value).join(", ");
    change(l.attribute(kind), text(before), text(after));
  }
  if (!same(before.notes, after.notes)) lines.push(l.notes);
  if (!same([before.groups, before.portrait, before.citations, before.searches], [after.groups, after.portrait, after.citations, after.searches])) lines.push(l.other);

  if (!lines.length) return [l.other];
  if (lines.length <= MAX_LINES) return lines;
  return [...lines.slice(0, MAX_LINES - 1), l.more(lines.length - MAX_LINES + 1)];
}
