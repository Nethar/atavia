// Přenosná verze (ZIP na flashku): odkud běží a co se v ní liší. Zálohy nedělá, o nové verzi
// jen řekne a otevře stránku Stažení. Viz features/portable.rs v src-tauri.
import { openUrl } from "@tauri-apps/plugin-opener";
import { moveAll } from "./move";

/** Složka přenosné verze (vloží ji program před načtením stránky); u nainstalované chybí. */
const root = (globalThis as { __ATAVIA_PORTABLE__?: string }).__ATAVIA_PORTABLE__ ?? null;

export const isPortable = root !== null;

/** Oddíl stránky Stažení s postupem, jak přenosnou verzi aktualizovat. */
const PORTABLE_PAGE = "https://atavia.nethar.cz/stazeni.html#prenosna";

export const openPortablePage = () => openUrl(PORTABLE_PAGE);

// Program je jinde než minule (jiné písmeno flash disku): posunou se i zapamatované cesty.
// Děje se při načtení modulu, tedy dřív, než recent.ts naposledy otevřené rodokmeny přečte.
const ROOT_KEY = "portableRoot";
if (root !== null) {
  const last = localStorage.getItem(ROOT_KEY);
  if (last && last !== root) {
    for (const key of ["recentFiles", "folder-export", "tree-copy"]) {
      try {
        const saved = localStorage.getItem(key);
        if (saved) localStorage.setItem(key, JSON.stringify(moveAll(JSON.parse(saved), last, root)));
      } catch {
        // nečitelné nastavení zůstane, jak je
      }
    }
  }
  if (last !== root) localStorage.setItem(ROOT_KEY, root);
}
