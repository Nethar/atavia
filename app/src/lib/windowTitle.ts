// Titulek okna programu: název a soubor otevřeného rodokmenu, ať je poznat i na hlavním panelu
// Windows a v nabídce Okno na Macu.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { tx } from "$lib/features/tree-name/texts";
import { fileName } from "$lib/recent";

/** Nastaví titulek podle otevřeného rodokmenu; bez rodokmenu zůstane jen název programu. */
export function showTreeInTitle(tree: { name: string; path: string | null } | null) {
  getCurrentWindow()
    .setTitle(tree?.path ? `${tx().windowTitle(tree.name, fileName(tree.path))} — Atavia 2` : "Atavia 2")
    .catch((e) => console.error("Titulek okna se nenastavil:", e));
}
