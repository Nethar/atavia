// Drobné pomůcky sdílené funkcemi (dřív měla každá funkce vlastní kopii).

/** Text chyby z jádra (UiError) nebo jiné výjimky pro zobrazení uživateli. */
export function errorText(e: unknown): string {
  return (e as { message?: string } | null)?.message ?? String(e);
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
