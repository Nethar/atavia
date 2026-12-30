// Drobné pomůcky sdílené funkcemi (dřív měla každá funkce vlastní kopii).

/** Text chyby z jádra (UiError) nebo jiné výjimky pro zobrazení uživateli. */
export function errorText(e: unknown): string {
  return (e as { message?: string } | null)?.message ?? String(e);
}

/** První letopočet v textu data („okolo 950“, „12.3.1890“, „mezi 1885 a 1890“, s nečitelnou číslicí „19xx“); bez něj prázdný. */
export function yearOf(date: string | null | undefined): string {
  return /\b[12][\dx?]{3}|\d{3,4}/i.exec(date ?? "")?.[0] ?? "";
}

/** „před“ a „po“ na začátku data ve všech jazycích programu a z GEDCOMu (jako v jádru, `date.rs`). */
const LIMIT = /^\s*(před|pred|bef|before|vor|przed|avant|antes(?: de)?|po|aft|after|nach|après|apres|depois(?: de)?)\s/i;

/** Rok tak, jak se má ukázat: u data s jedinou hranicí i s ní („po 1908“, s pevnou mezerou), jinak jako `yearOf`. */
export function shownYear(date: string | null | undefined): string {
  const year = yearOf(date);
  const limit = year && LIMIT.exec(date ?? "")?.[1].toLowerCase();
  return limit ? `${limit} ${year}`.replace(/ /g, "\u00a0") : year;
}

/** Roky od–do: „1867–1908“, s hranicí „1867 – po 1908“ (pomlčka mezi víc slovy má mezery). */
export function yearSpan(from: string, to: string): string {
  return /\s/.test(from + to) ? `${from} – ${to}` : `${from}–${to}`;
}

/** Rok jako číslo; nečitelné číslice („19xx“) nahradí `digit`: 0 = nejstarší možný rok, 9 = nejnovější. Bez roku null. */
export function yearNumber(date: string | null | undefined, digit: 0 | 9 = 0): number | null {
  const year = yearOf(date);
  return year ? Number(year.replace(/\D/g, String(digit))) : null;
}

/** Má uživatel v seznamu osob zapnuté ID? Stejnou volbou se řídí ID i jinde (kniha rodu, vztah k jiné osobě). */
export function listShowsIds(): boolean {
  try {
    return !!JSON.parse(localStorage.getItem("list") ?? "{}").showId;
  } catch {
    // bez uložené volby seznamu se ID neukazují
    return false;
  }
}

/** Text bezpečně vložitelný do SVG nebo HTML (i do hodnoty atributu v uvozovkách). */
export function escapeXml(s: string): string {
  return s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
}

/**
 * Název souboru bez znaků, které Windows ani macOS v názvu nedovolí.
 * Prázdný název nahradí `fallback`.
 */
export function safeFileName(name: string, fallback: string, replacement = "_"): string {
  return name.replace(/[\\/:*?"<>|]+/g, replacement).trim() || fallback;
}
