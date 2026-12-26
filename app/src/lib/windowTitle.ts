// Titulek okna programu: soubor otevřeného rodokmenu, ať je poznat i na hlavním panelu Windows
// a v nabídce Okno na Macu.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { fileName } from "$lib/recent";

/** Nastaví titulek podle cesty k rodokmenu; bez rodokmenu zůstane jen název programu. */
export function showFileInTitle(path: string | null | undefined) {
  getCurrentWindow()
    .setTitle(path ? `${fileName(path)} — Atavia 2` : "Atavia 2")
    .catch((e) => console.error("Titulek okna se nenastavil:", e));
}
