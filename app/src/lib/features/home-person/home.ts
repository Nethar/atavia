// Domovská osoba (🏠): rodokmen se otevře na ní a tlačítko v horní liště na ni vrátí.
// Ukládá se v rodokmenu (příkaz set_home_person), takže platí na každém počítači.
import { invoke } from "@tauri-apps/api/core";
import type { TreeOverview } from "$lib/types";

/** Domovská osoba, pokud je nastavená a v rodokmenu pořád je. */
export function homeOf(tree: TreeOverview | null): number | null {
  const id = tree?.home_person ?? null;
  return id !== null && tree!.people.some((p) => p.id === id) ? id : null;
}

/** Nastaví domovskou osobu, nebo ji zruší (null). */
export async function setHome(tree: TreeOverview, id: number | null): Promise<void> {
  await invoke("set_home_person", { id });
  tree.home_person = id;
}
