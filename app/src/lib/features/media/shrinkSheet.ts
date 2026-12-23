// Tabulka v okně Zmenšit snímky: skupiny, zbytek rodokmenu a celek v jedné jednotce
// zaokrouhlené tak, aby se sloupce daly na obrazovce sečíst.

export interface SheetGroup {
  before: number;
  after: number;
  /** Zaškrtnutá skupina; nezaškrtnutá zůstane, jak je. */
  on: boolean;
}

export interface Sheet {
  /** Skupiny v pořadí, jak přišly: velikost teď a po zmenšení. */
  groups: [number, number][];
  free: [number, number];
  rest: [number, number];
  total: [number, number];
}

/** Velikosti v násobcích `step` bajtů. `actual` = skutečná velikost rodokmenu po zmenšení. */
export function sheet(groups: SheetGroup[], free: number, total: number, step: number, actual?: number): Sheet {
  const round = (n: number) => Math.round(n / step);
  const rows = groups.map((g): [number, number] => [round(g.before), round(g.on ? g.after : g.before)]);
  const sum = (column: 0 | 1) => rows.reduce((n, r) => n + r[column], 0);
  const before = round(total);
  const rest = Math.max(0, before - sum(0) - round(free));
  const after = actual === undefined ? sum(1) + rest : round(actual);
  return {
    groups: rows,
    free: [round(free), 0],
    rest: [rest, Math.max(0, after - sum(1))],
    total: [before, after],
  };
}
