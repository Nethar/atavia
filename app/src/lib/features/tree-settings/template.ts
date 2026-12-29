// Šablona obsahu boxů vybraná v panelu Nastavení stromu: hotová (PRESETS), nebo vlastní řádky.
import { canonicalStyle, normalizeStyle, PRESETS, type BoxLine, type BoxStyle } from "$lib/boxStyle";

/** Kam se odkládají vlastní řádky: výchozí vzhled a vzhled uložených stromů zvlášť, aby se nepřepsaly. */
const KEY = { default: "treeBoxOwn", view: "treeBoxOwnView" };
export type OwnStore = keyof typeof KEY;
const canonical = (lines: BoxLine[]) => canonicalStyle(normalizeStyle({ lines })).lines;
const same = (a: BoxLine[], b: BoxLine[]) => JSON.stringify(canonical(a)) === JSON.stringify(canonical(b));

/** Pořadí hotové šablony se stejnými řádky, nebo „own“. */
export function templateOf(lines: BoxLine[]): number | "own" {
  const i = PRESETS.findIndex((p) => same(p.style.lines ?? [], lines));
  return i < 0 ? "own" : i;
}

/** Vlastní řádky odložené při přepnutí na hotovou šablonu, aby se daly vybrat znovu. */
export function savedOwn(store: OwnStore = "default"): BoxLine[] | null {
  try {
    const lines = JSON.parse(localStorage.getItem(KEY[store]) ?? "null");
    return Array.isArray(lines) && lines.length ? canonical(lines) : null;
  } catch {
    return null;
  }
}

/** Odloží vlastní řádky; hotová šablona se neodkládá. */
export function keepOwn(lines: BoxLine[], store: OwnStore = "default") {
  if (templateOf(lines) === "own") localStorage.setItem(KEY[store], JSON.stringify(canonical(lines)));
}

/** Změna vzhledu po výběru hotové šablony. Šablona s dlouhými řádky rozšíří jen boxy pevné šířky. */
export function presetPatch(i: number, style: BoxStyle): Partial<BoxStyle> {
  const p = PRESETS[i].style;
  return { lines: structuredClone(p.lines), ...(p.wide && !style.auto ? { wide: true } : {}) };
}
