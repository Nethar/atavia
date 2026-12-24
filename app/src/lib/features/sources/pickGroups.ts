// Seskupení výběru z rodokmenu po lidech: nahoře osoby, u kterých zápis právě vzniká, pak věci
// z knihy vybrané v zápisu, příbuzní od nejbližších a nakonec ostatní lidé od naposledy přidaných.
// Každá položka je jen jednou, v první skupině, do které patří (svatba u partnera, který je výš).

export interface Pickable {
  /** Osoby, kterých se zápis nebo fotka týká. */
  people: number[];
  /** Kniha (prameny), ze které je. */
  sources: number[];
}

export interface PickGroup<T> {
  kind: "person" | "book" | "nobody" | "all";
  /** Osoba skupiny `person`. */
  person: number | null;
  items: T[];
}

export interface PickOrder {
  /** Osoby zápisu, který se přidává. */
  current: number[];
  /** Příbuzní od nejbližších. */
  near: number[];
  /** Kniha už vybraná v zápisu. */
  book: number | null;
}

/** `items` jsou v pořadí, v jakém se mají ukázat uvnitř skupin. */
export function pickGroups<T extends Pickable>(items: T[], { current, near, book }: PickOrder): PickGroup<T>[] {
  if (!current.length) return items.length ? [{ kind: "all", person: null, items }] : [];
  const rank = new Map<number, number>();
  for (const id of [...current, ...near]) if (!rank.has(id)) rank.set(id, rank.size);
  const inRecord = new Set(current);
  const people = new Map<number, T[]>();
  const fromBook: T[] = [];
  const nobody: T[] = [];
  for (const item of items) {
    let best: number | null = null;
    for (const id of item.people)
      if (best === null || (rank.get(id) ?? Infinity) < (rank.get(best) ?? Infinity)) best = id;
    if (book !== null && item.sources.includes(book) && !(best !== null && inRecord.has(best))) fromBook.push(item);
    else if (best === null) nobody.push(item);
    else {
      const list = people.get(best);
      if (list) list.push(item);
      else people.set(best, [item]);
    }
  }
  const ids = [...people.keys()];
  const group = (id: number): PickGroup<T> => ({ kind: "person", person: id, items: people.get(id) ?? [] });
  const known = ids.filter((id) => rank.has(id)).sort((a, b) => (rank.get(a) ?? 0) - (rank.get(b) ?? 0));
  return [
    ...known.filter((id) => inRecord.has(id)).map(group),
    ...(fromBook.length ? [{ kind: "book" as const, person: null, items: fromBook }] : []),
    ...known.filter((id) => !inRecord.has(id)).map(group),
    // bez řazení: první výskyt je naposledy přidaná věc osoby
    ...ids.filter((id) => !rank.has(id)).map(group),
    ...(nobody.length ? [{ kind: "nobody" as const, person: null, items: nobody }] : []),
  ];
}

/** Prvních `limit` položek ve skupinách (víc náhledů najednou by se načítalo dlouho). */
export function firstItems<T>(groups: PickGroup<T>[], limit: number): PickGroup<T>[] {
  const out: PickGroup<T>[] = [];
  for (const g of groups) {
    if (limit <= 0) break;
    out.push({ ...g, items: g.items.slice(0, limit) });
    limit -= g.items.length;
  }
  return out;
}
