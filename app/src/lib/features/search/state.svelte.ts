// Poslední hledání: po přechodu na osobu a novém otevření okna zůstanou dotaz i výsledky.
import type { SearchResult, TextField } from "./api";

/** Kolik osob se ukáže najednou („Ukázat další“ přidá stejný počet). */
export const PAGE = 200;

export const last = $state({
  text: "",
  from: "",
  to: "",
  /** Druh události v zadaných letech, prázdné = kterákoli. */
  event: "",
  /** Filtr: jen nálezy v tomto údaji. */
  field: null as TextField | null,
  /** U míst hledat i v jiných názvech a nadřazených místech. */
  placeHierarchy: true,
  limit: PAGE,
});

/** Výsledky a dotaz (i s verzí rodokmenu), ke kterému patří. */
class Found {
  value = $state.raw<{ key: string; result: SearchResult } | null>(null);
}
export const found = new Found();

/** Připraví hledání slov ve všech údajích (z rychlého skoku). */
export function searchEverywhere(text: string) {
  Object.assign(last, { text, from: "", to: "", event: "", field: null, limit: PAGE });
}
