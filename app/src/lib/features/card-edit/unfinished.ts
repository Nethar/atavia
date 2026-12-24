// Řádky, které uživatel na kartě teprve přidal a ještě nevyplnil (nová událost, příčina,
// svědek, další jméno …). Neukládají se, a znovu načtená karta je proto nezná.
import type { EventData, Name, PersonData } from "../../types";

const filled = (s: string | undefined) => !!s?.trim();
const emptyName = (n: Name) => ![n.given, n.surname, n.prefix_title, n.suffix_title].some(filled);
const emptyAttribute = (a: PersonData["attributes"][number]) => !filled(a.value);
const emptyDetail = (d: EventData["details"][number]) => !filled(d.value) && !d.person;
const emptyEvent = (e: EventData) =>
  e.id === null && !filled(e.date) && !filled(e.place) && !filled(e.description) && e.details.every(emptyDetail) && !e.citations?.length;

/** Údaje bez nevyplněných řádků, tak jak se ukládají. */
export function compact(d: PersonData): PersonData {
  return {
    ...d,
    names: d.names.filter((n, i) => i === 0 || !emptyName(n)),
    attributes: d.attributes.filter((a) => !emptyAttribute(a)),
    events: d.events.map((e) => ({ ...e, details: e.details.filter((x) => !emptyDetail(x)) })).filter((e) => !emptyEvent(e)),
  };
}

/** Do načtených řádků vrátí na jejich místo prázdné řádky z formuláře, které v nich nejsou. */
function carry<T>(fresh: T[], shown: T[], empty: (row: T, i: number) => boolean, same: (a: T, b: T) => boolean): T[] {
  const spare = fresh.filter(empty);
  const rows = [...fresh];
  shown.forEach((row, i) => {
    if (!empty(row, i)) return;
    const there = spare.findIndex((s) => same(s, row));
    if (there >= 0) spare.splice(there, 1);
    else rows.splice(i, 0, row);
  });
  return rows;
}

/** Znovu načtené údaje (události už v pořadí formuláře) i s řádky, které uživatel mezitím
 *  přidal: uložení předchozí změny může doběhnout až po přidání a řádek by mu zmizel pod rukama.
 *  Druhy `single` může mít osoba jen jednou, prázdná se k vyplněné nevrací. */
export function keepUnfinished(fresh: PersonData, shown: PersonData, single: readonly string[]): PersonData {
  const kind = (a: { kind: string }, b: { kind: string }) => a.kind === b.kind;
  const has = (k: string) => single.includes(k) && fresh.events.some((e) => e.kind === k);
  const events = carry(fresh.events, shown.events, (e) => emptyEvent(e) && !has(e.kind), kind);
  return {
    ...fresh,
    names: carry(fresh.names, shown.names, (n, i) => i > 0 && emptyName(n), () => true),
    attributes: carry(fresh.attributes, shown.attributes, emptyAttribute, kind),
    events: events.map((e, i) => {
      const was = shown.events[i];
      // jen u téže události; právě uložená má ve formuláři ještě prázdné číslo
      if (!was || was === e || was.kind.trim() !== e.kind.trim() || (was.id !== null && was.id !== e.id)) return e;
      return { ...e, details: carry(e.details, was.details, emptyDetail, kind) };
    }),
  };
}
