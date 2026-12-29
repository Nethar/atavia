// Které velké novinky po aktualizaci ukázat: jen ty novější než verze, ze které uživatel přišel.
import type { NewsItem } from "./items";

const KEY = "whatsNew.version";
/** Poslední verze, která si předchozí verzi ještě nepamatovala. */
export const LAST_WITHOUT_MEMORY = "2.1.29";

/** Porovná čísla verzí 2.x.y (přípona předběžné verze se nebere v úvahu). */
export function compareVersions(a: string, b: string): number {
  const parts = (v: string) => v.split("-")[0].split(".").map(Number);
  const x = parts(a);
  const y = parts(b);
  for (let i = 0; i < 3; i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) - (y[i] ?? 0);
  return 0;
}

/**
 * Novinky mezi předchozí a nynější verzí, nejnovější první.
 * `previous` = verze při minulém spuštění; `null` = program si ji nepamatuje:
 * buď je tu úplně poprvé (`firstRun`, neukáže se nic), nebo se aktualizoval ze starší verze.
 */
export function newsSince(items: NewsItem[], previous: string | null, current: string, firstRun: boolean): NewsItem[] {
  if (previous === null && firstRun) return [];
  const from = previous ?? LAST_WITHOUT_MEMORY;
  return items.filter((n) => n.version !== "next" && compareVersions(n.version, from) > 0 && compareVersions(n.version, current) <= 0);
}

export function previousVersion(): string | null {
  return localStorage.getItem(KEY);
}

/** Zapamatuje si verzi, jejíž novinky už uživatel viděl. Návrat ke starší verzi ji nesníží. */
export function rememberVersion(current: string) {
  const previous = previousVersion();
  if (previous === null || compareVersions(current, previous) > 0) localStorage.setItem(KEY, current);
}
