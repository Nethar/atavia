// Poslední hledání: po přechodu na osobu a novém otevření okna zůstanou dotaz i výsledky.
import { ALL_TEXT_FIELDS, type DateField, type DateMode, type SearchResult, type TextField } from "./api";

export const last = $state({
  tab: "text" as "text" | "date",
  text: "",
  fields: ["given", "surname", "birth_surname"] as TextField[],
  /** U míst hledat i v jiných názvech a nadřazených místech. */
  placeHierarchy: true,
  dateFields: ["birth"] as DateField[],
  mode: "exact" as DateMode,
  from: "",
  to: "",
  result: null as SearchResult | null,
  /** Verze rodokmenu, ke které výsledky patří. */
  version: -1,
  /** Okno má hned po otevření hledat (z rychlého skoku). */
  run: false,
});

/** Připraví hledání slov ve všech údajích; spustí se, jakmile je okno Hledat otevřené. */
export function searchEverywhere(text: string) {
  Object.assign(last, { tab: "text", text, fields: [...ALL_TEXT_FIELDS], placeHierarchy: true, result: null, run: true });
}
