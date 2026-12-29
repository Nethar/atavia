// Nabídky nové verze z GitHubu a z vlastní domény (viz features/updates.rs v src-tauri).
// Vrací jednu aktualizaci s nejnovější verzí; když se její soubor nestáhne nebo neprojde
// kontrolou podpisu, zkusí se nabídka z druhého místa.
import { invoke } from "@tauri-apps/api/core";
import { Update, type DownloadEvent } from "@tauri-apps/plugin-updater";

type UpdateMetadata = ConstructorParameters<typeof Update>[0];

/** Zjistí novou verzi (`periodic`: půlhodinová kontrola během práce); bez ní vrátí null. */
export async function checkUpdate(periodic = false): Promise<Update | null> {
  const offers = (
    await invoke<UpdateMetadata[]>("update_check", { periodic })
  ).map((m) => new Update(m));
  const [best, ...rest] = offers;
  if (!best) return null;
  const install = best.downloadAndInstall.bind(best);
  best.downloadAndInstall = async (onEvent?: (e: DownloadEvent) => void) => {
    let error: unknown;
    for (const offer of [
      install,
      ...rest.map((o) => o.downloadAndInstall.bind(o)),
    ]) {
      try {
        return await offer(onEvent);
      } catch (e) {
        error = e;
      }
    }
    throw error;
  };
  return best;
}
