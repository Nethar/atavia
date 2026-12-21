// Srozumitelný popis chyby aktualizace: technický text (např. „error sending request for url …“)
// uživateli nic neřekne, ukazuje se jen pod „Podrobnosti“. Modul nemá závislosti, aby šel testovat.

/** Kdy chyba nastala: při zjišťování nové verze, nebo při jejím stahování a instalaci. */
export type Stage = "check" | "install";

/**
 * Druh chyby pro hlášku: nejde se spojit se serverem (`connect`), nová verze se jinak nezjistila
 * (`check`, např. chybí balíček pro tento způsob instalace), nestáhla se, nebo nenainstalovala.
 */
export type FailureKind = "connect" | "check" | "download" | "install";

export interface UpdateFailure {
  kind: FailureKind;
  /** Technický text chyby pro Podrobnosti. */
  detail: string;
}

/** Stránka webu, odkud jde novou verzi stáhnout ručně. */
export const DOWNLOAD_PAGE = "https://atavia.nethar.cz/stazeni.html";

// Chyby spojení z knihovny reqwest a operačního systému (Windows, macOS, Linux).
const NETWORK =
  /error sending request|connect|connection|timed? ?out|dns|resolve|lookup|network|unreachable|tls|ssl|certificate|proxy|os error 1006\d|os error 1100\d|reset by peer|broken pipe|decoding response body|unexpected eof/i;

/** Je chyba nejspíš problém se spojením (zablokovaný internet, výpadek)? */
export function isNetworkError(e: unknown): boolean {
  return NETWORK.test(String(e));
}

/** Popis chyby aktualizace pro okno Aktualizace. */
export function describeFailure(stage: Stage, e: unknown): UpdateFailure {
  const detail = String(e instanceof Error ? e.message : e).trim();
  const network = isNetworkError(detail);
  if (stage === "check") return { kind: network ? "connect" : "check", detail };
  return { kind: network ? "download" : "install", detail };
}

// Chyba z tlačítka Aktualizovat v horní liště: hlavní okno otevře okno Aktualizace a to ji ukáže.
let pending: UpdateFailure | null = null;

/** Předá chybu instalace oknu Aktualizace, které se vzápětí otevře. */
export function reportFailure(failure: UpdateFailure): void {
  pending = failure;
}

/** Vyzvedne předanou chybu (jen jednou). */
export function takeReportedFailure(): UpdateFailure | null {
  const f = pending;
  pending = null;
  return f;
}
