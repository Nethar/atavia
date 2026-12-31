// Země, kde uživatel pátrá (Nastavení → Ostatní). Podle nich se nabízí obecné věci, které
// nejdou určit podle obce, třeba historické události na časové ose nebo místa v Polsku, Rakousku a Německu. Archivy u osoby se řídí
// obcí a na této volbě nezávisí. Nesouvisí s jazykem programu, ten jen určí výchozí výběr.
import { invoke } from "@tauri-apps/api/core";
import { recentFiles } from "$lib/recent";
import { choiceFor, parseChoice, type Choice, type Country } from "./choice";

const KEY = "researchCountries";

function load(): Choice | null {
  try {
    return parseChoice(localStorage.getItem(KEY));
  } catch {
    return null;
  }
}

const state = $state<{ countries: Country[] }>({ countries: load()?.countries ?? ["CZ"] });

function save(choice: Choice): void {
  state.countries = choice.countries;
  // seznam obcí v jádru nabízí místa Polska, Rakouska a Německa jen tomu, kdo tam pátrá
  invoke("set_countries", { countries: choice.countries }).catch(() => {});
  try {
    localStorage.setItem(KEY, JSON.stringify(choice));
  } catch {
    // bez úložiště platí jen do zavření okna
  }
}

/** Vybrané země. */
export function countries(): Country[] {
  return state.countries;
}

/** Volba uživatele. */
export function setCountries(list: Country[]): void {
  save({ countries: list, auto: false });
}

/** Výchozí výběr podle jazyka; volá se po spuštění a po změně jazyka. */
export function countriesFor(lang: string): void {
  save(choiceFor(lang, load(), recentFiles().length > 0));
}
