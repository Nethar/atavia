// Tabulky v oknech Zmenšit snímky a přesunu fotek: skupiny, zbytek rodokmenu a celek v jedné jednotce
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

/** Kolik ušetří zmenšení snímků (okno Zmenšit snímky). */
export interface Savings {
  /** Skupiny v pořadí, jak přišly: velikost a kolik by převod ušetřil. */
  groups: { size: number; saves: number }[];
  free: number;
  /** Fotky a soubory, kterým převod nepomůže. */
  others: number;
  /** Zbylé údaje rodokmenu. */
  data: number;
  total: number;
  /** Úspora zaškrtnutých skupin a prázdného místa. */
  saved: number;
  after: number;
}

/** Úspora v násobcích `step` bajtů. `stored` = všechny fotky a soubory včetně skupin. */
export function savings(groups: SheetGroup[], free: number, stored: number, total: number, step: number): Savings {
  const round = (n: number) => Math.round(n / step);
  const rows = groups.map((g) => ({ size: round(g.before), saves: round(g.before - g.after) }));
  const whole = round(total);
  const rest = Math.max(0, whole - rows.reduce((n, r) => n + r.size, 0) - round(free));
  const others = Math.min(rest, round(stored - groups.reduce((n, g) => n + g.before, 0)));
  const saved = round(free) + rows.reduce((n, r, i) => n + (groups[i].on ? r.saves : 0), 0);
  return { groups: rows, free: round(free), others, data: rest - others, total: whole, saved, after: whole - saved };
}
