// Nepovedená záloha by jinak zůstala skrytá; ukáže se v chybovém pruhu okna.
// Nezachycené chyby okna hlídá features/diagnostics.
import { listen } from "@tauri-apps/api/event";

/**
 * Hlídá zálohy. `onBackup` dostane popis chyby (každý jiný popis jen jednou za běh programu).
 * Vrací odhlášení.
 */
export function watchProblems(onBackup: (detail: string) => void): () => void {
  const reported = new Set<string>();
  const off = listen<string>("backup-failed", (e) => {
    if (reported.has(e.payload)) return;
    reported.add(e.payload);
    onBackup(e.payload);
  });
  return () => {
    off.then((f) => f()).catch(() => null);
  };
}
