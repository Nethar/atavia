// Pokrytí předků ve vějíři: řádky pruhů, souhrn a počet mezikruží.
import { locale } from "$lib/i18n";
import type { GenerationStat } from "../gaps/types";

/** Odpověď jádra (atavia_core::research::coverage). */
export interface Coverage {
  /** Od rodičů po nejstarší známou generaci a jedna prázdná za ní. */
  generations: GenerationStat[];
  people: number;
  documented: number;
}

export interface CoverageRow {
  from: number;
  /** Poslední generace řádku; `null` = i všechny starší. */
  to: number | null;
  known: number;
  expected: number;
  remaining: number;
  /** Nic nechybí ani tady, ani v žádné nižší generaci. */
  done: boolean;
}

/** Pokrytí pod tímto podílem se na konci spojí do jednoho řádku. */
const TAIL = 0.01;

/** Řádky pruhů: generace po jedné, nejstarší s nepatrným pokrytím dohromady. */
export function coverageRows(generations: GenerationStat[]): CoverageRow[] {
  let tail = generations.length;
  while (tail > 0 && generations[tail - 1].known < generations[tail - 1].expected * TAIL) tail--;
  if (generations.length - tail < 2) tail = generations.length;
  let complete = true;
  const rows: CoverageRow[] = generations.slice(0, tail).map((g) => {
    complete &&= g.known === g.expected;
    return { from: g.generation, to: g.generation, known: g.known, expected: g.expected, remaining: g.remaining, done: complete };
  });
  const rest = generations.slice(tail);
  if (rest.length) {
    const sum = (list: GenerationStat[], key: "known" | "expected" | "remaining") => list.reduce((n, g) => n + g[key], 0);
    // prázdná generace za nejstarší známou jen říká, kolik rodičů chybí; možná místa nezvyšuje
    const inhabited = rest.filter((g) => g.known > 0);
    rows.push({
      from: rest[0].generation,
      to: null,
      known: sum(rest, "known"),
      expected: sum(inhabited.length ? inhabited : rest.slice(0, 1), "expected"),
      remaining: sum(rest, "remaining"),
      done: false,
    });
  }
  return rows;
}

/** Souhrn za generace, které vějíř ukazuje (nejvýš po nejstarší známou). */
export function coverageTotal(generations: GenerationStat[], shown: number): { upTo: number; known: number; expected: number } {
  const used = generations.filter((g) => g.generation <= shown && g.known > 0);
  return {
    upTo: used.length,
    known: used.reduce((n, g) => n + g.known, 0),
    expected: used.reduce((n, g) => n + g.expected, 0),
  };
}

/** Podíl v procentech; 100 % jen když opravdu nic nechybí, pod 1 % s desetinným místem. */
export function coveragePercent(known: number, expected: number): string {
  const p = expected ? (known * 100) / expected : 0;
  const value = known < expected ? Math.min(99, p) : p;
  const digits = value > 0 && value < 1 ? 1 : 0;
  const shown = digits ? Math.max(0.1, value) : value;
  return (shown / 100).toLocaleString(locale(), { style: "percent", minimumFractionDigits: digits, maximumFractionDigits: digits });
}

/** Nejužší výseč (ve stupních), kterou jde v celém vějíři ještě rozeznat. */
const NARROWEST = 0.7;

/** Kolik mezikruží ukázat samo: známé generace a jednu za nimi, dokud nejsou políčka moc úzká. */
export function autoGenerations(total: number, span: number): number {
  const legible = Math.floor(Math.log2(span / NARROWEST));
  return Math.max(2, Math.min(total + 1, legible));
}
