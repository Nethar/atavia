// Události osoby mají pořadí podle života: narození, křest, ostatní, úmrtí, pohřeb. Stejné pořadí má
// jádro (`EVENT_ORDER` v card.rs). Řadí se jen při načtení a nová událost jde rovnou na své místo,
// takže se řádky při psaní data nehýbou.
const FIRST = ["birth", "baptism"];
const LAST = ["death", "cremation", "burial", "probate"];

const rank = (kind: string) => {
  const last = LAST.indexOf(kind);
  if (last >= 0) return FIRST.length + 1 + last;
  const first = FIRST.indexOf(kind);
  return first >= 0 ? first : FIRST.length;
};

/** Seřadí události; stejně zařazené zůstanou v pořadí, v jakém jsou. */
export function lifeOrder<T extends { kind: string }>(events: T[]): T[] {
  return [...events].sort((a, b) => rank(a.kind) - rank(b.kind));
}

/** Kam nová událost patří: za poslední stejně zařazenou, jinak před ty, které jsou za ní. */
export function eventPlace(events: { kind: string }[], kind: string): number {
  const same = events.findLastIndex((e) => rank(e.kind) === rank(kind));
  if (same >= 0) return same + 1;
  const next = events.findIndex((e) => rank(e.kind) > rank(kind));
  return next < 0 ? events.length : next;
}
