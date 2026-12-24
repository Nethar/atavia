// Události osoby mají pořadí podle života: narození, křest, ostatní podle data, úmrtí, pohřeb.
// Stejné pořadí má jádro (`EVENT_ORDER` v card.rs a event_order.rs). Při psaní se řádky nehýbou:
// podle data se na kartě řadí až po sbalení události (EventsEditor).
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

/** Řadí se událost podle data? Narození, křest, úmrtí a pohřeb mají pevné místo. */
export const datedOrder = (kind: string) => rank(kind) === FIRST.length;

/** Pořadí podle data (indexy do `keys`): událost bez data zůstane hned za tou, za kterou je. */
export function byDate(keys: (number | null)[]): number[] {
  let anchor = [-Infinity, 0];
  const at = keys.map((key, i) => (key === null ? anchor : (anchor = [key, i])));
  return keys.map((_, i) => i).sort((a, b) => (at[a][0] === at[b][0] ? 0 : at[a][0] - at[b][0]) || at[a][1] - at[b][1] || a - b);
}

type Row = { id: number | null; kind: string };

/** Znovu načtené události (po uložení, Zpět) v pořadí, v jakém už ve formuláři jsou, aby se
 *  nehýbala ta, do které se píše. Druhy `manual` mají pořadí mezi sebou podle načtených. */
export function keepOrder<T extends Row>(fresh: T[], shown: Row[], manual: readonly string[]): T[] {
  const taken = new Set<number>();
  const take = (find: (e: Row) => boolean) => {
    const i = shown.findIndex((e, k) => !taken.has(k) && find(e));
    if (i >= 0) taken.add(i);
    return i;
  };
  const known = new Set(shown.map((e) => e.id));
  const at = fresh.map((f) => (f.id !== null && known.has(f.id) ? take((e) => e.id === f.id) : -1));
  // právě uložená nová událost má ve formuláři ještě prázdné číslo
  fresh.forEach((f, i) => {
    if (at[i] < 0) at[i] = take((e) => e.id === null && e.kind.trim() === f.kind);
  });
  for (const kind of manual) {
    const rows = fresh.map((_, i) => i).filter((i) => fresh[i].kind === kind && at[i] >= 0);
    const places = rows.map((i) => at[i]).sort((a, b) => a - b);
    rows.forEach((i, n) => (at[i] = places[n]));
  }
  // událost, která ve formuláři nebyla (vrácená tlačítkem Zpět), jde za svou předchozí
  at.forEach((a, i) => {
    if (a < 0) at[i] = i ? at[i - 1] : -1;
  });
  const order = fresh.map((_, i) => i).sort((a, b) => at[a] - at[b] || a - b);
  return lifeOrder(order.map((i) => fresh[i]));
}
