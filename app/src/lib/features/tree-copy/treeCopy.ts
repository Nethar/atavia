// Uložit kopii: celý rodokmen i s fotkami do dalšího souboru, otevřený zůstává původní.
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { t } from "$lib/i18n";
import { flushEdits } from "$lib/leave";
import { fileName } from "$lib/recent";
import { tx } from "./texts";

/** Složka poslední kopie (JSON, u přenosné verze ji po změně písmena disku opraví portable.ts). */
const KEY = "tree-copy";

function lastFolder(): string | null {
  try {
    const dir = JSON.parse(localStorage.getItem(KEY) ?? "null");
    return typeof dir === "string" ? dir : null;
  } catch {
    return null;
  }
}

/** Dnešní datum jako 2026-12-24: kopie se ve složce samy řadí podle času. */
function today(): string {
  const d = new Date();
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

/**
 * Zeptá se, kam kopii uložit, a uloží ji i s rozepsanými úpravami. `onstart` se zavolá,
 * až je místo vybrané. Vrací název souboru kopie, nebo null, když uživatel okno zavřel.
 */
export async function saveTreeCopy(name: string, onstart: () => void): Promise<string | null> {
  const defaultPath = await invoke<string>("suggest_copy_path", { dir: lastFolder(), name, date: today() });
  // Testy ovládání podstrčí cestu, nativní okno uložení se v nich ovládat nedá.
  const path =
    (window as unknown as { __treeSave?: string }).__treeSave ??
    (await save({ title: tx().title, defaultPath, filters: [{ name: t().app.filterAtavia, extensions: ["atavia"] }] }));
  if (!path) return null;
  onstart();
  await flushEdits();
  const saved = await invoke<string>("save_tree_copy", { path });
  const file = fileName(saved);
  localStorage.setItem(KEY, JSON.stringify(saved.slice(0, saved.length - file.length)));
  return file;
}
