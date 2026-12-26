// Přenosná verze: kde je rodokmen, který se má otevřít. Zvlášť od portable.ts, který načítají
// i texty nápovědy (a s nimi skript překladů, kde okno s otázkou není).
import { invoke } from "@tauri-apps/api/core";
import { chooseScope } from "$lib/scopeQuestion.svelte";
import { replaceTree } from "./move";
import { isPortable } from "./portable";
import { tx } from "./texts";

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
