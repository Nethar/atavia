// Země, kde uživatel pátrá: výběr při prvním spuštění a po změně jazyka. Bez závislostí
// na rozhraní (choice.test.mjs).

export const COUNTRIES = ["CZ", "SK"] as const;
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

/**
 * Volba pro daný jazyk. Kdo už program používá (`used`), tomu nic nezmizí: Slovensko se ve
 * slovenštině jen přidá k Česku. Vlastní volba uživatele se nikdy nemění.
 */
export function choiceFor(lang: string, saved: Choice | null, used: boolean): Choice {
  if (saved && !saved.auto) return saved;
  const before = saved?.countries ?? ["CZ"];
  if (lang === "sk") return { countries: used ? COUNTRIES.filter((c) => c === "SK" || before.includes(c)) : ["SK"], auto: true };
  if (lang === "cs" && !before.includes("CZ")) return { countries: used ? [...COUNTRIES] : ["CZ"], auto: true };
  return { countries: before, auto: true };
}
