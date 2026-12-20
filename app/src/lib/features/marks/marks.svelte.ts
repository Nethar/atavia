// Zvýraznění osob na kartě a ve stromech (volby v Nastavení › Karta a strom, výchozí vypnuté):
// přímí předci domovské osoby (🏠) a děti zemřelé v útlém věku.
// Volby si pamatuje počítač; seznam osob počítá jádro (příkaz lineage_marks).
const STORAGE_KEY = "lineageMarks";

export interface MarkPrefs {
  /** Zvýraznit přímé předky domovské osoby. */
  ancestors: boolean;
  /** Zmenšit a ztlumit děti zemřelé mladší než `youngAge` let. */
  young: boolean;
  youngAge: number;
}

export const DEFAULT_PREFS: MarkPrefs = { ancestors: false, young: false, youngAge: 15 };

function load(): MarkPrefs {
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    return normalize(raw);
  } catch {
    return { ...DEFAULT_PREFS };
  }
}

function normalize(raw: Partial<MarkPrefs>): MarkPrefs {
  const age = Math.round(Number(raw.youngAge));
  return {
    ancestors: !!raw.ancestors,
    young: !!raw.young,
    youngAge: Number.isFinite(age) && age >= 1 && age <= 30 ? age : DEFAULT_PREFS.youngAge,
  };
}

export const markPrefs: MarkPrefs = $state(load());

export function saveMarkPrefs(next: MarkPrefs): void {
  Object.assign(markPrefs, normalize(next));
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(markPrefs));
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

// změna v jiném okně programu (a nastavení z testů ovládání)
if (typeof window !== "undefined") {
  window.addEventListener("storage", (e) => {
    if (e.key === STORAGE_KEY) Object.assign(markPrefs, load());
  });
}

/** Výsledek z jádra pro otevřený rodokmen. */
export const marks = $state({
  ancestors: new Set<number>(),
  /** Věk při úmrtí krátce slovy („1 měsíc“) u dětí zemřelých v útlém věku. */
  young: new Map<number, string>(),
});

export function setMarks(ancestors: number[], young: { id: number; age: string }[]): void {
  marks.ancestors = new Set(ancestors);
  marks.young = new Map(young.map((y) => [y.id, y.age]));
}

/** Je osoba přímým předkem domovské osoby (a je volba zapnutá)? */
export function isDirectAncestor(id: number): boolean {
  return markPrefs.ancestors && marks.ancestors.has(id);
}

/** Věk dítěte zemřelého v útlém věku, jinak undefined. */
export function youngDeathAge(id: number): string | undefined {
  return markPrefs.young ? marks.young.get(id) : undefined;
}

/** Zvýraznění boxu osoby ve stromu. */
export type BoxMark = "ancestor" | "young";

export function boxMark(id: number): BoxMark | undefined {
  if (isDirectAncestor(id)) return "ancestor";
  if (youngDeathAge(id)) return "young";
  return undefined;
}

/** Barvy boxů pro tisk a export (na obrazovce podle motivu v TreeBox). */
export const PRINT_COLORS: Record<BoxMark, { fill: string; stroke: string }> = {
  ancestor: { fill: "#fdeceb", stroke: "#c0392b" },
  young: { fill: "#f1f2f4", stroke: "#9aa1ab" },
};
