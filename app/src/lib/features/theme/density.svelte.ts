// Kompaktní vzhled: menší okraje a mezery v celém okně (písmo zůstává, to řídí Velikost písma).
// Není výchozí; pamatuje se na počítači. Styly jsou v compact.css.
import "./compact.css";

const STORAGE_KEY = "atavia.density";

/** Zapnutý kompaktní vzhled (reaktivní). */
export const density = $state<{ compact: boolean }>({ compact: savedCompact() });

/** Uložená volba (vypnuto, když žádná není). */
export function savedCompact(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === "compact";
  } catch {
    return false;
  }
}

/** Použije volbu na okno (bez uložení, např. jako náhled v Nastavení). */
export function applyCompact(on: boolean) {
  density.compact = on;
  if (on) document.documentElement.dataset.density = "compact";
  else delete document.documentElement.dataset.density;
}

/** Uloží volbu a použije ji. */
export function saveCompact(on: boolean) {
  try {
    if (on) localStorage.setItem(STORAGE_KEY, "compact");
    else localStorage.removeItem(STORAGE_KEY);
  } catch {
    // bez úložiště platí volba jen do zavření programu
  }
  applyCompact(on);
}
