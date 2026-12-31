// Zvýraznění osob na kartě a v seznamu (volby v Nastavení › Karta osoby, výchozí vypnuté):
// přímí předci domovské osoby (🏠) a děti zemřelé v útlém věku. Stromy mají vlastní volby
// ve vzhledu boxů (`homeAncestors`, `youngDead` v boxStyle.ts).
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

/** Nejvyšší věková hranice (Nastavení i Vzhled boxů); jádro vrací všechny zemřelé mladší. */
export const YOUNG_MAX = 30;

/** Výsledek z jádra pro otevřený rodokmen. */
export const marks = $state({
  /** Má rodokmen domovskou osobu? */
  home: false,
  /** Přímí předci domovské osoby (bez ohledu na volby, ty řeší karta a strom každý sám). */
  ancestors: new Set<number>(),
  /** Děti zemřelé mladší než YOUNG_MAX let: celé roky a věk krátce slovy („1 měsíc“). */
  young: new Map<number, { years: number; age: string }>(),
});

export function setMarks(home: boolean, ancestors: number[], young: { id: number; years: number; age: string }[]): void {
  marks.home = home;
  marks.ancestors = new Set(ancestors);
  marks.young = new Map(young.map((y) => [y.id, { years: y.years, age: y.age }]));
}

/** Je osoba přímým předkem domovské osoby (a je volba zapnutá)? Karta a seznam osob. */
export function isDirectAncestor(id: number): boolean {
  return markPrefs.ancestors && marks.ancestors.has(id);
}

/** Je osoba přímým předkem domovské osoby? Stromy, kde o zvýraznění rozhoduje vzhled boxů. */
export function isHomeAncestor(id: number): boolean {
  return marks.ancestors.has(id);
}

/** Věk dítěte zemřelého mladší než `limit` let, jinak undefined. */
export function diedYoung(id: number, limit: number): string | undefined {
  const y = marks.young.get(id);
  return y && y.years < limit ? y.age : undefined;
}

/** Věk dítěte zemřelého v útlém věku pro kartu (volba v Nastavení), jinak undefined. */
export function youngDeathAge(id: number): string | undefined {
  return markPrefs.young ? diedYoung(id, markPrefs.youngAge) : undefined;
}

/** Barvy boxu přímého předka domovské osoby pro tisk a export (na obrazovce v TreeBox). */
export const ANCESTOR_PRINT = { fill: "#f9ecea", stroke: "#c0392b" };

/** Barvy boxu dítěte zemřelého v útlém věku pro tisk a export (na obrazovce podle motivu v TreeBox). */
export const YOUNG_PRINT = { fill: "#f1f2f4", stroke: "#9aa1ab" };
