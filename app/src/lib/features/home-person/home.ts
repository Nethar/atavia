// Domovská osoba (🏠): tlačítko v horní liště na ni vrátí a podle volby v Nastavení se na ní
// rodokmen i otevře (výchozí je naposledy prohlížená osoba).
// Ukládá se v rodokmenu (příkaz set_home_person), takže platí na každém počítači.
import { invoke } from "@tauri-apps/api/core";
import type { TreeOverview } from "$lib/types";
import { otherSettings } from "../other-settings/prefs.svelte";

/** Domovská osoba, pokud je nastavená a v rodokmenu pořád je. */
export function homeOf(tree: TreeOverview | null): number | null {
  const id = tree?.home_person ?? null;
  return id !== null && tree!.people.some((p) => p.id === id) ? id : null;
}

/**
 * Osoba, na které se rodokmen otevře: naposledy prohlížená, s volbou `openOnHome` domovská.
 * Když taková není, první v rodokmenu.
 */
export function openingPerson(tree: TreeOverview): number | null {
  const last = tree.people.some((p) => p.id === tree.active_person) ? tree.active_person : null;
  const home = homeOf(tree);
  return (otherSettings().openOnHome ? (home ?? last) : last) ?? tree.people[0]?.id ?? null;
}

/** Nastaví domovskou osobu, nebo ji zruší (null). */
export async function setHome(tree: TreeOverview, id: number | null): Promise<void> {
  await invoke("set_home_person", { id });
  tree.home_person = id;
}
