// Vodorovné čáry k dětem u osoby s více svazky: děti všech svazků stojí v jedné řadě, takže čára
// jednoho svazku často vede pod druhým. Ve stejné výšce by splynuly, proto má každá svou výšku.

/** Děti jednoho svazku: odkud čára vychází a středy boxů dětí (polohy v řadě). */
export interface ChildGroup {
  from: number;
  kids: number[];
}

/** Čáry blíž než tohle už vypadají jako jedna. */
const TOUCH = 10;
/** Obvyklý rozestup výšek. */
const STEP = 10;

/**
 * Hloubka vodorovné čáry každého svazku mezi `top` a `bottom`; když se žádné nepotkají, je to `mid`.
 * Výš (blíž k rodičům) vede ta, která jde ven přes začátek druhé, takže se čáry nekříží.
 */
export function childBars(groups: ChildGroup[], mid: number, top: number, bottom: number): number[] {
  /** Svazky, jejichž čára musí být níž než čára svazku i. */
  const lower = groups.map((): number[] => []);
  groups.forEach((a, i) =>
    groups.forEach((b, j) => {
      if (!a.kids.length || !b.kids.length || a.from > b.from || (a.from === b.from && i >= j)) return;
      if (Math.max(...a.kids) > b.from - TOUCH) lower[j].push(i);
      else if (Math.min(...b.kids) < a.from + TOUCH) lower[i].push(j);
    }),
  );
  const under = new Map<number, number>();
  /** Kolik čar nejvýš vede pod čárou svazku i. */
  const count = (i: number, path: Set<number>): number => {
    if (under.has(i)) return under.get(i)!;
    path.add(i);
    const n = Math.max(0, ...lower[i].filter((j) => !path.has(j)).map((j) => 1 + count(j, path)));
    path.delete(i);
    under.set(i, n);
    return n;
  };
  const ranks = groups.map((_, i) => count(i, new Set()));
  const last = Math.max(0, ...ranks);
  const step = last ? Math.min(STEP, Math.max(0, bottom - top) / last) : 0;
  const first = Math.max(top, Math.min(bottom - last * step, mid - (last * step) / 2));
  return ranks.map((r) => first + (last - r) * step);
}
