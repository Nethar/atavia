// Barevné řádky v boxech stromu a u spojnic partnerů: jejich místo a barvy na papíře.
// Řádek je obecný (písmeno, text, podbarvení), obrazovka i tisk kreslí tatáž data.

/** Podbarvení řádku: máme zápis, známe údaj, nevíme, nebo bez podbarvení. */
export type RowTone = "record" | "known" | "unknown" | "plain";

/** Údaje, které jdou v boxu ukázat pod narozením a úmrtím. */
export type Extra = "residence" | "occupation";
export const EXTRAS: Extra[] = ["residence", "occupation"];
/** Značky (domek, brašna) v místě písmene řádku. */
export const EXTRA_ICONS: Record<Extra, string> = {
  residence: "M6 10.4L10.5 6.2l4.5 4.2M7.5 9.4v4.8h6v-4.8",
  occupation: "M6 8.2h9v6h-9zM8.7 8.2v-1.9h3.6v1.9",
};

/** Co je v legendě navíc: jen to, co je ve stromu opravdu vidět. */
export interface LegendParts {
  extras: Extra[];
  /** Ve stromu je neověřený otec nebo matka (podbarvené jméno). */
  unverified: boolean;
}

/** Podklad jména neověřeného rodiče: za pruhem pohlaví a zarovnaný s řádky pod ním. */
export const nameMarkBox = (w: number) => ({ x: 10, y: 4, w: w - 17, h: 37, rx: 5 });
/** O kolik se podbarvené jméno posune, aby se nedotýkalo okraje podkladu. */
export const NAME_MARK_SHIFT = 3;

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
  /** Údaj navíc (bydliště, povolání): značka místo písmene a celý text v bublině, klik patří boxu. */
  extra?: { kind: Extra; hint: string };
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
