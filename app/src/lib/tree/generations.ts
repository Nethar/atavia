// Počítadlo generací nad stromem: kolik jich strom ukazuje a kolik jich rodokmen má.

/** Hodnota počítadla „všechny generace“; víc jich jádro nevrátí (`tree::MAX_GENERATIONS`). */
export const ALL_GENERATIONS = 100;
/**
 * Kolik generací nejvýš dostane prázdná místa pro neznámé předky. S každou další se jejich
 * počet zdvojnásobí (12 generací je 8 190 míst), víc by okno neuneslo.
 */
export const BLANK_GENERATIONS = 12;

/** Generace předků a potomků, které má osoba zapsané. */
export interface TreeDepth {
  up: number;
  down: number;
}

/**
 * Kolik generací strom ukazuje při zvoleném počtu `value` a kam až ho jde zvýšit.
 * `total` je počet zapsaných generací (null, dokud se nenačte), `blanks` říká, do které
 * generace jdou prázdná místa (0 = žádná, za poslední zapsanou generaci se pak nejde).
 */
export function generationRange(value: number, total: number | null, min = 1, blanks = 0): { shown: number; max: number } {
  const wanted = Math.min(ALL_GENERATIONS, Math.max(min, Math.round(Number(value) || min)));
  if (total === null) return { shown: wanted, max: ALL_GENERATIONS };
  const max = Math.max(total, blanks);
  if (wanted >= ALL_GENERATIONS) return { shown: blanks ? Math.max(total, min) : total, max };
  return { shown: Math.min(wanted, max), max };
}
