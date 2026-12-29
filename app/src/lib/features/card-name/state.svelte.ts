// Jméno osoby na proužku nad odrolovanou kartou: karta ho sem zapíše, jakmile její nadpis odjede
// z obrazovky, a hlavní okno ho ukáže (CardName.svelte).
import type { Sex } from "$lib/types";

export type ScrolledName = {
  name: string;
  /** Roky života, prázdné, když nejsou známé nebo jsou v Nastavení vypnuté. */
  years: string;
  /** Celá data do bubliny. */
  dates: string;
  sex: Sex;
  /** Vrátí kartu na začátek. */
  toTop: () => void;
};

/** `shown` je null, dokud je nadpis karty vidět (nebo karta není otevřená). */
export const cardName = $state<{ shown: ScrolledName | null }>({ shown: null });
