// Jak se v seznamech a přehledech ukazuje příjmení žen (jako „Zobrazovat rodné příjmení“
// v Ancestry 1): rodné (výchozí, jak je v rodopisu zvykem), nebo po sňatku. Platí v celém programu,
// pamatuje se na počítači. Ve stromech podle ní ukazuje údaj {příjmení} (boxStyle.ts).
// Volbu dostane i jádro (stejně jako jazyk), aby stejně skládalo jména, která rozhraní
// dostává hotová: výročí, vějíř, statistika, PDF, web … (`names.rs`).
import { invoke } from "@tauri-apps/api/core";

const KEY = "atavia.nameMode";

type Surnames = { surname: string; birth_surname: string; sex?: string; wedded?: boolean };

/** Ukládá se jen výslovná volba; bez ní platí výchozí rodné příjmení. */
function load(): boolean {
  try {
    return localStorage.getItem(KEY) !== "married";
  } catch {
    return true;
  }
}

/** Zapnuté rodné příjmení (reaktivní); `applied` roste, když změnu převzalo i jádro. */
export const nameMode = $state({ birth: load(), applied: 0 });

function tellCore(): Promise<unknown> {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return Promise.resolve();
  return invoke("set_birth_surnames", { on: nameMode.birth }).catch(() => {});
}
// hned při spuštění, dřív než se otevře rodokmen
tellCore();

export function setBirthSurnameMode(on: boolean) {
  nameMode.birth = on;
  try {
    localStorage.setItem(KEY, on ? "birth" : "married");
  } catch {
    // bez úložiště platí volba jen do zavření programu
  }
  tellCore().then(() => nameMode.applied++);
}

/** Příjmení podle volby; osoba s jediným příjmením ho má vždy, ať je to které chce. */
export function shownSurname(p: Surnames): string {
  return nameMode.birth ? p.birth_surname || p.surname : p.surname || p.birth_surname;
}

/**
 * Druhé příjmení drobně u jména: „roz. Dvořáková“ (ukazuje se příjmení po sňatku),
 * nebo „provd. Nováková“ (ukazuje se rodné; u mužů a u žen bez manželství „pozd. Dvořák“).
 * Prázdné, když osoba druhé příjmení nemá.
 */
export function otherSurname(p: Surnames): { kind: "born" | "married" | "later"; name: string } | null {
  if (!p.surname || !p.birth_surname || p.surname === p.birth_surname) return null;
  if (!nameMode.birth) return { kind: "born", name: p.birth_surname };
  return { kind: p.sex === "Male" || !p.wedded ? "later" : "married", name: p.surname };
}
