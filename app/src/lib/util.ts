// Drobné pomůcky sdílené funkcemi (dřív měla každá funkce vlastní kopii).

/** Text chyby z jádra (UiError) nebo jiné výjimky pro zobrazení uživateli. */
export function errorText(e: unknown): string {
  return (e as { message?: string } | null)?.message ?? String(e);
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
