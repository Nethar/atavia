// Čára od rodičů k dítěti nemá těsně nad dítětem uskočit o kousek stranou. Boxy mohou být různě
// široké, takže střed spojnice rodičů nebývá nad středem dítěte: děti se svou řadou posunou pod něj
// (nebo řádek rodičů nad ně), a co zbude, srovná `snapStart` posunutím začátku čáry.

/** O kolik smí čára vyjít vedle středu spojnice rodičů, aby vedla rovně (není to poznat). */
const SNAP = 5;
/** Větší odchylka je u dětí s rodinou záměr (osoba stojí vedle partnera), ne nepřesnost. */
export const NEAR = 24;

/** Začátek čáry k dětem: skoro nad dítětem se posune přesně nad něj. */
export function snapStart(from: number, kids: number[]): number {
  const k = nearest(from, kids);
  return k !== undefined && Math.abs(k - from) <= SNAP ? k : from;
}

function nearest(from: number, kids: number[]): number | undefined {
  return kids.length ? kids.reduce((a, b) => (Math.abs(b - from) < Math.abs(a - from) ? b : a)) : undefined;
}

/** Děti jednoho svazku v řadě: kde začínají a končí, středy jejich boxů a odkud k nim vede čára. */
export interface KidRow {
  from: number;
  start: number;
  end: number;
  kids: number[];
  /** Jediné dítě bez rodiny: patří pod rodiče, ať je odchylka jakákoli. */
  alone: boolean;
}

/** O kolik posunout děti svazku, aby čára k nejbližšímu dítěti vedla rovně (0 = nechat). */
export function wantedShift(g: KidRow): number {
  const k = nearest(g.from, g.kids);
  if (k === undefined) return 0;
  const d = g.from - k;
  return g.alone || Math.abs(d) <= NEAR ? d : 0;
}

/**
 * Posuny dětí více svazků v pásu `lo`–`hi`: děti jednoho svazku se posunou, jen když se vejdou
 * celé a k sousedním zůstane mezera `gap`.
 */
export function groupShifts(groups: KidRow[], lo: number, hi: number, gap: number): number[] {
  const want = groups.map(wantedShift);
  const out = groups.map(() => 0);
  const full = groups.map((_, i) => i).filter((i) => groups[i].kids.length);
  // vlevo se posouvá odleva a vpravo odprava, aby si sousedé uvolnili místo
  full.forEach((i, n) => {
    const left = n ? groups[full[n - 1]].end + out[full[n - 1]] + gap : lo;
    if (want[i] < 0 && groups[i].start + want[i] >= left - 0.01) out[i] = want[i];
  });
  for (let n = full.length - 1; n >= 0; n--) {
    const i = full[n];
    const right = n < full.length - 1 ? groups[full[n + 1]].start + out[full[n + 1]] - gap : hi;
    if (want[i] > 0 && groups[i].end + want[i] <= right + 0.01) out[i] = want[i];
  }
  return out;
}

/** Čára od rodičů k dětem na ploše: kde začíná a kde jsou středy boxů dětí. */
export interface ChildLine {
  from: number;
  parents: string[];
  kids: { key: string; x: number }[];
}

/**
 * Kam se dají přichytit přesouvané boxy: posuny, po kterých stojí některé z přesouvaných dětí
 * přesně pod začátkem čáry od rodičů. Rodiče se přitom hýbat nesmí. Box, za který se táhne, je první.
 */
export function stickPoints(lines: ChildLine[], moving: (key: string) => boolean, grabbed?: string): number[] {
  const out: number[] = [];
  for (const l of lines) {
    if (l.parents.some(moving)) continue;
    for (const k of l.kids) if (moving(k.key)) out[k.key === grabbed ? "unshift" : "push"](l.from - k.x);
  }
  return out;
}

/** Posun přichycený k prvnímu bodu v dosahu, nebo undefined. */
export function stick(points: number[], dx: number, reach: number): number | undefined {
  return points.find((p) => Math.abs(p - dx) < reach);
}
