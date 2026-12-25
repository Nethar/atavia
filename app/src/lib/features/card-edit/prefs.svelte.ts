// Úpravy přímo na kartě osoby (jako v Ancestry 1): volba v Nastavení.
// Stav je reaktivní, aby se karta po uložení nastavení hned přepnula.
import { completeLayout, defaultLayout, type Columns, type SectionLayout } from "./sections";

const STORAGE_KEY = "cardEditInline";

function load(): boolean {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw === null ? true : raw === "1";
  } catch {
    return true;
  }
}

// Roky života u jmen na kartě (záhlaví i příbuzní), výchozí zapnuto.
const YEARS_KEY = "cardYears";

function loadYears(): boolean {
  try {
    return localStorage.getItem(YEARS_KEY) !== "0";
  } catch {
    return true;
  }
}

// Rozložení karty: podle šířky okna, nebo vždy jeden, dva či tři sloupce.
export type CardLayout = "auto" | "one" | "two" | "three";
const LAYOUT_KEY = "cardLayout";

function loadLayout(): CardLayout {
  try {
    const raw = localStorage.getItem(LAYOUT_KEY);
    return raw === "one" || raw === "two" || raw === "three" ? raw : "auto";
  } catch {
    return "auto";
  }
}

// Mini strom a pruh s cestou v záhlaví karty, výchozí zapnuto.
const MINI_KEY = "cardMiniTree";

function loadMini(): boolean {
  try {
    return localStorage.getItem(MINI_KEY) !== "0";
  } catch {
    return true;
  }
}

// Předem připravená políčka pro křest, kmotry, svědky a příčinu úmrtí, výchozí zapnuto.
const PREPARED_KEY = "preparedFields";

function loadPrepared(): boolean {
  try {
    return localStorage.getItem(PREPARED_KEY) !== "0";
  } catch {
    return true;
  }
}

// Šířky sloupců karty posunuté čárou: podíly (součet 1), zvlášť pro dva a pro tři sloupce.
// Podíl místo bodů, aby platil i na jiném monitoru; bez uložené hodnoty výchozí šířky.
const SHARES_KEY = { 2: "cardColumns2", 3: "cardColumns3" } as const;
export type ColumnCount = keyof typeof SHARES_KEY;

function loadShares(count: ColumnCount): number[] | null {
  try {
    const shares = (localStorage.getItem(SHARES_KEY[count]) ?? "").split(",").map(Number);
    const sum = shares.reduce((a, b) => a + b, 0);
    return shares.length === count && shares.every((s) => s > 0) && Math.abs(sum - 1) < 0.01 ? shares : null;
  } catch {
    return null;
  }
}

// Pořadí oddílů karty ve sloupcích po přetažení, zvlášť pro jeden, dva a tři sloupce.
const SECTIONS_KEY = { 1: "cardSections1", 2: "cardSections2", 3: "cardSections3" } as const;
const COLUMNS: Columns[] = [1, 2, 3];

function loadSections(columns: Columns): unknown {
  try {
    return JSON.parse(localStorage.getItem(SECTIONS_KEY[columns]) ?? "null");
  } catch {
    return null;
  }
}

const state = $state({
  inline: load(),
  years: loadYears(),
  layout: loadLayout(),
  mini: loadMini(),
  prepared: loadPrepared(),
  sections: { 1: loadSections(1), 2: loadSections(2), 3: loadSections(3) } as Record<Columns, unknown>,
  shares: { 2: loadShares(2), 3: loadShares(3) } as Record<ColumnCount, number[] | null>,
});

// změna v jiném okně programu (a nastavení z testů ovládání)
if (typeof window !== "undefined") {
  window.addEventListener("storage", (e) => {
    if (e.key === STORAGE_KEY) state.inline = load();
    if (e.key === YEARS_KEY) state.years = loadYears();
    if (e.key === LAYOUT_KEY) state.layout = loadLayout();
    if (e.key === MINI_KEY) state.mini = loadMini();
    if (e.key === PREPARED_KEY) state.prepared = loadPrepared();
    for (const n of COLUMNS) if (e.key === SECTIONS_KEY[n]) state.sections[n] = loadSections(n);
    if (e.key === SHARES_KEY[2]) state.shares[2] = loadShares(2);
    if (e.key === SHARES_KEY[3]) state.shares[3] = loadShares(3);
  });
}

/** Upravovat údaje osoby přímo na kartě (výchozí), jinak tlačítkem Upravit v okně. */
export function inlineCardEditing(): boolean {
  return state.inline;
}

export function setInlineCardEditing(on: boolean): void {
  state.inline = on;
  try {
    localStorage.setItem(STORAGE_KEY, on ? "1" : "0");
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/** Ukazovat roky života u jmen na kartě osoby (výchozí zapnuto). */
export function cardYears(): boolean {
  return state.years;
}

export function setCardYears(on: boolean): void {
  state.years = on;
  try {
    localStorage.setItem(YEARS_KEY, on ? "1" : "0");
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/** Rozložení karty osoby (výchozí podle šířky okna). */
export function cardLayout(): CardLayout {
  return state.layout;
}

export function setCardLayout(layout: CardLayout): void {
  state.layout = layout;
  try {
    localStorage.setItem(LAYOUT_KEY, layout);
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/** Ukazovat v záhlaví karty nejbližší rodinu a pruh s cestou (výchozí zapnuto). */
export function cardMiniTree(): boolean {
  return state.mini;
}

export function setCardMiniTree(on: boolean): void {
  state.mini = on;
  try {
    localStorage.setItem(MINI_KEY, on ? "1" : "0");
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/** Připravit při zápisu narození, sňatku a úmrtí políčka pro křest, kmotry, svědky a příčinu (výchozí zapnuto). */
export function preparedFields(): boolean {
  return state.prepared;
}

export function setPreparedFields(on: boolean): void {
  state.prepared = on;
  try {
    localStorage.setItem(PREPARED_KEY, on ? "1" : "0");
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/** Podíly šířek sloupců karty nastavené čárou; `null` = výchozí. */
export function cardColumnShares(count: ColumnCount): number[] | null {
  return state.shares[count];
}

export function setCardColumnShares(count: ColumnCount, shares: number[] | null): void {
  state.shares[count] = shares;
  try {
    if (shares) localStorage.setItem(SHARES_KEY[count], shares.map((s) => s.toFixed(4)).join(","));
    else localStorage.removeItem(SHARES_KEY[count]);
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/** Oddíly karty po sloupcích: přetažené, nebo výchozí. */
export function cardSections(columns: Columns): SectionLayout {
  return completeLayout(state.sections[columns], defaultLayout(columns, state.inline));
}

/** Některé rozložení (pro jakýkoli počet sloupců) je jiné než výchozí. */
export function cardSectionsMoved(): boolean {
  return COLUMNS.some((n) => state.sections[n] !== null);
}

export function setCardSections(columns: Columns, layout: SectionLayout | null): void {
  state.sections[columns] = layout;
  try {
    if (layout) localStorage.setItem(SECTIONS_KEY[columns], JSON.stringify(layout));
    else localStorage.removeItem(SECTIONS_KEY[columns]);
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/** Vrátí výchozí pořadí oddílů pro všechny počty sloupců. */
export function resetCardSections(): void {
  for (const n of COLUMNS) setCardSections(n, null);
}
