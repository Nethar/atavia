// Převody mezi kartou osoby a daty formuláře.
import type { CardEvent, EventData, Name, PersonCard, PersonData, PersonSummary, Sex } from "./types";

export function emptyName(kind: Name["kind"] = "Primary"): Name {
  return { given: "", surname: "", prefix_title: "", suffix_title: "", kind };
}

export function emptyEvent(kind: string): EventData {
  return { id: null, kind, date: "", place: "", description: "", details: [], unverified: false, verify_note: "", citations: [] };
}

export function eventData(e: CardEvent): EventData {
  return {
    id: e.id,
    kind: e.kind,
    date: e.date,
    place: e.place,
    description: e.description,
    details: e.details.map((d) => ({ ...d })),
    primary: e.primary,
    unverified: e.unverified,
    verify_note: e.verify_note,
    citations: (e.citations ?? []).map((c) => ({ ...c })),
  };
}

/** Hlavní jméno je ve formuláři vždy první, i prázdné: jádro prázdná jména neukládá, takže osoba
 *  zadaná jen s rodným příjmením ho nemá a chyběla by pole pro křestní jméno a příjmení. */
export function editableNames(names: Name[]): Name[] {
  const primary = names.find((n) => n.kind === "Primary");
  return [primary ?? emptyName(), ...names.filter((n) => n !== primary)].map((n) => ({ ...n }));
}

export function cardToData(card: PersonCard): PersonData {
  return {
    sex: card.person.sex,
    living: card.person.living,
    locked: card.locked,
    names: editableNames(card.names),
    events: card.events.map(eventData),
    attributes: card.attributes.map((a) => ({ kind: a.kind, value: a.value })),
    notes: card.notes.map((n) => ({ ...n })),
    groups: [...card.group_ids],
    citations: (card.citations ?? []).map((c) => ({ ...c })),
    searches: (card.searches ?? []).map((s) => ({ ...s })),
    person: { id: card.person.id, portrait: card.person.portrait },
  };
}

export function newPersonData(sex: Sex | null = null, surname = ""): PersonData {
  const name = emptyName();
  // bydliště a povolání jsou při zakládání osoby otevřené hned, matrika je uvádí skoro vždy; úmrtí se
  // většinou dohledává později, proto je ve formuláři jen odkaz „+ Úmrtí“ (EventsEditor);
  // pořadí je stejné jako na kartě osoby
  const events = ["birth", "residence", "occupation"].map(emptyEvent);
  name.surname = surname;
  return {
    sex,
    living: true,
    locked: false,
    names: [name],
    events,
    attributes: [],
    notes: [],
  };
}

/** Porovnání jako řazení seznamu osob v jádře (příjmení, jinak rodné; jméno; id; COLLATE NOCASE). */
function nocase(a: string, b: string): number {
  const fold = (x: string) => x.replace(/[A-Z]/g, (c) => c.toLowerCase());
  const x = fold(a);
  const y = fold(b);
  return x < y ? -1 : x > y ? 1 : 0;
}

export function comparePeople(a: PersonSummary, b: PersonSummary): number {
  return nocase(a.surname || a.birth_surname, b.surname || b.birth_surname) || nocase(a.given, b.given) || a.id - b.id;
}

/** Promítne změny seznamu osob do seřazeného seznamu (vrací nový seznam). */
export function applyPeopleDelta(
  people: PersonSummary[],
  delta: { changed: PersonSummary[]; removed: number[] },
): PersonSummary[] {
  const drop = new Set([...delta.removed, ...delta.changed.map((p) => p.id)]);
  const out = drop.size ? people.filter((p) => !drop.has(p.id)) : people.slice();
  for (const p of delta.changed) {
    let lo = 0;
    let hi = out.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (comparePeople(out[mid], p) < 0) lo = mid + 1;
      else hi = mid;
    }
    out.splice(lo, 0, p);
  }
  return out;
}

/** Stav štítku „neověřené“ pro pole data; u zatím prázdné události se štítek nenabízí. */
export function unverifiedState(e: EventData): boolean | undefined {
  return e.unverified || e.date.trim() || e.place.trim() || e.description.trim() ? !!e.unverified : undefined;
}
