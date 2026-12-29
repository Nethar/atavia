// Kontrola nové verze jednou za půl hodiny během práce (po spuštění se kontroluje v hlavním okně).
// Ptá se na latest-half-hourly.json místo latest.json, aby statistiky stahování dál počítaly
// spuštění programu. Když se v uplynulé půlhodině v programu nepracovalo, ptá se jen vlastní domény,
// aby se půlhodina nezapočítala do hodin práce (viz features/updates.rs v src-tauri).
import type { Update } from "@tauri-apps/plugin-updater";
import { newerOffer } from "./latest";
import { checkUpdate } from "./offers";

export const CHECK_EVERY_MS = 30 * 60 * 1000;

/**
 * Každou půlhodinu zjistí, jestli nevyšla nová verze, a nalezenou předá `onFound`
 * (hlavní okno pak ukáže stejné tlačítko „Aktualizovat“ jako po spuštění).
 * Kontroluje dál i po nalezení: `known` vrací už nalezenou aktualizaci a `onFound` dostane
 * jen novější (vydání mezitím nahradí starší soubory, tlačítko pak ukáže nové číslo).
 * Bez připojení tiše selže a zkusí to za půl hodiny. Vrací funkci, která kontrolu zastaví.
 */
export function startPeriodicCheck(
  known: () => Update | null,
  onFound: (u: Update) => void,
): () => void {
  const timer = setInterval(() => {
    checkUpdate(true)
      .then((u) => {
        const newer = newerOffer(known(), u);
        if (newer) onFound(newer);
      })
      .catch(() => null);
  }, CHECK_EVERY_MS);
  return () => clearInterval(timer);
}
