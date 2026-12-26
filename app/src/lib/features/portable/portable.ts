// Přenosná verze (ZIP na flashku): odkud běží a co se v ní liší. Zálohy nedělá, o nové verzi
// jen řekne a otevře stránku Stažení. Viz features/portable.rs v src-tauri.
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { chooseScope } from "$lib/scopeQuestion.svelte";
import { moveAll, replaceTree } from "./move";
import { tx } from "./texts";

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

const read = (key: string) => {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "null");
  } catch {
    return null;
  }
};

/** Rodokmeny, u kterých uživatel nechce kopii z disku programu; znovu se na ně neptá. */
const KEEP_KEY = "portableKeep";

/**
 * Rodokmen je na původním místě (`C:\cesta`) i na disku programu (`D:\cesta`, zkopírovaná celá
 * složka). Který se má otevřít, ví jen uživatel; bez otázky by snadno upravoval ten druhý.
 * Vrátí null, když se nemá otevřít žádný.
 */
async function original(path: string): Promise<string | null> {
  const keep: string[] = read(KEEP_KEY) ?? [];
  const copy = keep.includes(path) ? null : await invoke<string | null>("portable_copy", { path }).catch(() => null);
  if (!copy) return path;
  const choice = await chooseScope({
    title: tx().twoTitle,
    text: tx().twoText(path, copy),
    options: [{ label: tx().twoOpen(copy.slice(0, 2)), primary: true }, { label: tx().twoOpen(path.slice(0, 2)) }],
  });
  if (choice === 0) return copy;
  if (choice === 1) localStorage.setItem(KEEP_KEY, JSON.stringify([...keep, path]));
  return choice === 1 ? path : null;
}

/**
 * Kde rodokmen je teď. Zapamatovaný z disku počítače (`C:\cesta`) jinde není, ale jeho kopie
 * může být na stejném místě flash disku; pak se zapamatuje už jen ona i se složkou pro zálohu.
 * Je-li na obou místech, zeptá se; null = neotevírat.
 */
export async function currentPath(path: string): Promise<string | null> {
  if (!isPortable) return path;
  const find = (p: string) => invoke<string>("portable_path", { path: p }).catch(() => p);
  const moved = await find(path);
  const now = moved === path ? await original(path) : moved;
  if (now === null || now === path) return now;
  const folder = read("folder-export")?.[path];
  const saved = replaceTree(read("recentFiles"), read("folder-export"), path, now, typeof folder === "string" ? await find(folder) : null);
  localStorage.setItem("recentFiles", JSON.stringify(saved.recent));
  localStorage.setItem("folder-export", JSON.stringify(saved.folders));
  return now;
}
