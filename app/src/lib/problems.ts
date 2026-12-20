// Problémy, které by jinak zůstaly skryté: nepovedená záloha a chyba v okně, kterou nikdo
// nezachytil (tlačítko by pak „nic nedělalo“). Obojí se ukáže v chybovém pruhu okna.
import { listen } from "@tauri-apps/api/event";

/** Text chyby z výjimky, odmítnutého slibu nebo chyby z jádra (`{ message }`). */
function text(reason: unknown): string {
  if (reason instanceof Error) return reason.message;
  if (typeof reason === "string") return reason;
  if (reason && typeof reason === "object" && "message" in reason) return String((reason as { message: unknown }).message);
  return "";
}

/**
 * Hlídá zálohy a nezachycené chyby. `onBackup` dostane popis chyby zálohy (každý jiný popis
 * jen jednou za běh programu), `onError` popis nezachycené chyby. Vrací odhlášení.
 */
export function watchProblems(onBackup: (detail: string) => void, onError: (detail: string) => void): () => void {
  const reported = new Set<string>();
  const off = listen<string>("backup-failed", (e) => {
    if (reported.has(e.payload)) return;
    reported.add(e.payload);
    onBackup(e.payload);
  });
  const rejection = (e: PromiseRejectionEvent) => {
    const detail = text(e.reason);
    console.error("Nezachycená chyba", e.reason);
    if (detail) onError(detail);
  };
  window.addEventListener("unhandledrejection", rejection);
  return () => {
    window.removeEventListener("unhandledrejection", rejection);
    off.then((f) => f()).catch(() => null);
  };
}
