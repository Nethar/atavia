// Země, kde uživatel pátrá: výběr při prvním spuštění a po změně jazyka. Bez závislostí
// na rozhraní (choice.test.mjs).

export const COUNTRIES = ["CZ", "SK", "PL", "AT", "DE"] as const;
export type Country = (typeof COUNTRIES)[number];

export interface Choice {
  countries: Country[];
  /** Země určil program podle jazyka, uživatel je zatím neměnil. */
  auto: boolean;
}

/** Zapsaná volba, nebo null (žádná či poškozená). */
export function parseChoice(raw: string | null): Choice | null {
  try {
    const v = JSON.parse(raw ?? "null") as Partial<Choice> | null;
    if (!v || !Array.isArray(v.countries)) return null;
    return { countries: COUNTRIES.filter((c) => v.countries!.includes(c)), auto: v.auto === true };
  } catch {
    return null;
  }
}

/** Země, které jazyk předvyplní. Němčina patří Rakousku i Německu. */
const HOME: Record<string, Country[]> = { cs: ["CZ"], sk: ["SK"], pl: ["PL"], de: ["AT", "DE"] };

/**
 * Volba pro daný jazyk. Kdo už program používá (`used`), tomu nic nezmizí: Slovensko, Polsko
 * nebo Rakousko s Německem se ve svém jazyce jen přidá k dosavadnímu výběru. Vlastní volba uživatele se nikdy nemění.
 */
export function choiceFor(lang: string, saved: Choice | null, used: boolean): Choice {
  if (saved && !saved.auto) return saved;
  const before = saved?.countries ?? ["CZ"];
  const home = HOME[lang];
  if (!home || (lang === "cs" && before.includes("CZ"))) return { countries: before, auto: true };
  return { countries: used ? COUNTRIES.filter((c) => home.includes(c) || before.includes(c)) : home, auto: true };
}
