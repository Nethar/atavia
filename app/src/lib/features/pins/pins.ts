// Připnuté osoby (záložky): oddíl nad seznamem osob, při skrytém seznamu tlačítko v levém pruhu.
// Ukládají se v rodokmenu (příkaz set_pinned_people), takže platí na každém počítači.
import { invoke } from "@tauri-apps/api/core";
import type { PersonSummary, TreeOverview } from "$lib/types";

/** Připnuté osoby v pořadí připnutí; smazané se vynechají (po Zpět se vrátí i sem). */
export function pinnedOf(tree: TreeOverview): PersonSummary[] {
  if (!tree.pinned.length) return [];
  const wanted = new Set(tree.pinned);
  const found = new Map(tree.people.filter((p) => wanted.has(p.id)).map((p) => [p.id, p]));
  return tree.pinned.flatMap((id) => found.get(id) ?? []);
}

/** Připne osobu na konec oddílu, nebo ji odepne. */
export async function setPinned(tree: TreeOverview, id: number, on: boolean): Promise<void> {
  const rest = tree.pinned.filter((p) => p !== id);
  const ids = on ? [...rest, id] : rest;
  await invoke("set_pinned_people", { ids });
  tree.pinned = ids;
}
