// Úpravy přímo na kartě osoby (jako v Ancestry 1): volba v Nastavení.
// Stav je reaktivní, aby se karta po uložení nastavení hned přepnula.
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

const state = $state({ inline: load(), years: loadYears() });

// změna v jiném okně programu (a nastavení z testů ovládání)
if (typeof window !== "undefined") {
  window.addEventListener("storage", (e) => {
    if (e.key === STORAGE_KEY) state.inline = load();
    if (e.key === YEARS_KEY) state.years = loadYears();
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
