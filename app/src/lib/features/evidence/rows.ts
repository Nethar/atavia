// Barevné řádky v boxech stromu a u spojnic partnerů: jejich místo a barvy na papíře.
// Řádek je obecný (písmeno, text, podbarvení), obrazovka i tisk kreslí tatáž data.

/** Podbarvení řádku: máme zápis, známe údaj, nevíme, nebo bez podbarvení. */
export type RowTone = "record" | "known" | "unknown" | "plain";

export interface FactRow {
  key: string;
  x: number;
  y: number;
  w: number;
  tone: RowTone;
  letter: string;
  text: string;
  /** Bublina po najetí myší; bez ní na řádek nejde kliknout. */
  tip?: string;
}

export const ROW_H = 20;
/** Odsazení textu od písmena a místo pro fajfku na konci. */
export const ROW_TEXT = 22;
export const ROW_CHECK = 20;
/** Účaří textu v řádku. */
export const ROW_BASE = 14.3;

/** Světlé barvy pro tisk a export: podklad a písmo. */
export const PRINT_TONES: Record<RowTone, { fill: string; ink: string }> = {
  record: { fill: "#2a7348", ink: "#ffffff" },
  known: { fill: "#f2c063", ink: "#2a1f05" },
  unknown: { fill: "#e6e8ec", ink: "#5a616c" },
  plain: { fill: "none", ink: "#5f6670" },
};
