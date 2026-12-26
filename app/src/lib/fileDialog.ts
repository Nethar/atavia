// Okna systému pro výběr a uložení souboru; používají se odtud, ne přímo z doplňku.
// Windows si poslední složku pamatují podle názvu programu. Přenosná verze zkopírovaná jinam
// by proto nabízela složku té původní, a tak první okno po spuštění dostane složku od nás.
// Po prvním potvrzeném okně už si ji Windows pamatují správně.
import { invoke } from "@tauri-apps/api/core";
import { open as systemOpen, save as systemSave, type OpenDialogOptions, type OpenDialogReturn, type SaveDialogOptions } from "@tauri-apps/plugin-dialog";
import { isPortable } from "$lib/features/portable/portable";
import { recentFiles } from "$lib/recent";

let settled = !isPortable;

async function place<T extends { defaultPath?: string }>(options: T): Promise<T> {
  const name = options.defaultPath ?? "";
  // celou cestu si volající vybral sám
  if (settled || /[\\/]/.test(name)) return options;
  const dir = await invoke<string | null>("portable_folder", { tree: recentFiles()[0]?.path ?? null }).catch(() => null);
  return dir ? { ...options, defaultPath: name ? `${dir}\\${name}` : dir } : options;
}

export async function open<T extends OpenDialogOptions>(options: T): Promise<OpenDialogReturn<T>> {
  const picked = await systemOpen(await place(options));
  if (picked) settled = true;
  return picked;
}

export async function save(options: SaveDialogOptions): Promise<string | null> {
  const picked = await systemSave(await place(options));
  if (picked) settled = true;
  return picked;
}
