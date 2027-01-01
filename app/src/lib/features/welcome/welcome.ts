// Uvítání: ukáže se jen při úplně prvním spuštění Atavie a začíná výběrem jazyka.
import { invoke } from "@tauri-apps/api/core";
import { LANGUAGES, savedLanguage, setLanguage, type Lang } from "$lib/i18n";
import { pickLanguage } from "$lib/i18n/system";
import { recentFiles } from "$lib/recent";
import { countriesFor } from "../countries/state.svelte";

const KEY = "welcome.shown";

/** Ukázat uvítání? Jen jednou; v testech ovládání nikdy (nezapamatuje se ani tam). */
export function welcomeDue(automated: boolean): boolean {
  return !automated && localStorage.getItem(KEY) === null;
}

/** Uvítání se ukázalo: příště už ne. */
export function markWelcomeShown() {
  localStorage.setItem(KEY, new Date().toISOString().slice(0, 10));
}

/** Zeptat se na jazyk? Ne, když už je vybraný nebo když tu někdo s programem dřív pracoval (česky). */
export const languageDue = () => savedLanguage() === null && recentFiles().length === 0;

/** Přepne program do jazyka počítače, zatím bez uložení. */
export async function useSystemLanguage(): Promise<void> {
  const system = await invoke<string[]>("system_languages").catch(() => []);
  await tryLanguage(pickLanguage(system.length ? system : navigator.languages, LANGUAGES.map((l) => l.code)));
}

/** Přepne jazyk; `remember` ho i uloží. Podle jazyka se vybere i země, kde uživatel pátrá. */
export async function tryLanguage(lang: Lang, remember = false): Promise<void> {
  await setLanguage(lang, remember);
  countriesFor(lang);
}
