// Světlá nebo tmavá podoba okna: podle systému (výchozí), nebo vždy světlá či tmavá.
// Nezávisí na motivu; pamatuje se na počítači. Barvy přepíná atribut data-scheme na <html>
// ($lib/theme.css), rám okna a systémové nabídky program (setTheme v Tauri).
// Stejný klíč čte i app.html, aby okno mělo správné barvy hned od prvního vykreslení.
import { setTheme } from "@tauri-apps/api/app";

export const SCHEMES = ["system", "light", "dark"] as const;
export type Scheme = (typeof SCHEMES)[number];

const STORAGE_KEY = "atavia.scheme";

/** Tmavý vzhled okna podle systému, nebo podle toho, co mu nastavil setTheme. */
const systemDark = matchMedia("(prefers-color-scheme: dark)");

/** Podoba, která právě platí (i jako náhled v Nastavení). */
let current: Scheme = "system";
/** Rám okna je přepnutý jinak než podle systému. */
let forced = false;

/** Uložená podoba (podle systému, když žádná není nebo je neznámá). */
export function savedScheme(): Scheme {
  try {
    const v = localStorage.getItem(STORAGE_KEY);
    return v === "light" || v === "dark" ? v : "system";
  } catch {
    return "system";
  }
}

function paint() {
  document.documentElement.dataset.scheme = current === "system" ? (systemDark.matches ? "dark" : "light") : current;
}

function applyFrame() {
  if (!("__TAURI_INTERNALS__" in window) || (current === "system" && !forced)) return;
  forced = current !== "system";
  setTheme(current === "system" ? null : current).catch((e) => console.error("Podoba okna", e));
}

// Změna vzhledu systému za běhu. Na Linuxu přepne rám okna i při pevně zvolené podobě, tak se vrátí.
systemDark.addEventListener("change", () => {
  paint();
  if (current !== "system" && systemDark.matches !== (current === "dark")) applyFrame();
});

/** Použije podobu na okno (bez uložení, např. jako náhled v Nastavení). */
export function applyScheme(scheme: Scheme) {
  current = scheme;
  paint();
  applyFrame();
}

/** Uloží podobu a použije ji. */
export function saveScheme(scheme: Scheme) {
  try {
    if (scheme === "system") localStorage.removeItem(STORAGE_KEY);
    else localStorage.setItem(STORAGE_KEY, scheme);
  } catch {
    // bez úložiště platí podoba jen do zavření programu
  }
  applyScheme(scheme);
}
