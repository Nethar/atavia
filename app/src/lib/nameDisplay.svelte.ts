// Jak se v seznamech a přehledech ukazuje příjmení žen (jako „Zobrazovat rodné příjmení“
// v Ancestry 1): příjmení po sňatku (výchozí), nebo rodné. Platí v celém programu,
// pamatuje se na počítači. Ve stromech podle ní ukazuje údaj {příjmení} (boxStyle.ts).
const KEY = "atavia.nameMode";

type Surnames = { surname: string; birth_surname: string; sex?: string };

function load(): boolean {
  try {
    return localStorage.getItem(KEY) === "birth";
  } catch {
    return false;
  }
}

/** Zapnuté rodné příjmení (reaktivní). */
export const nameMode = $state({ birth: load() });

export function setBirthSurnameMode(on: boolean) {
  nameMode.birth = on;
  try {
    if (on) localStorage.setItem(KEY, "birth");
    else localStorage.removeItem(KEY);
  } catch {
    // bez úložiště platí volba jen do zavření programu
  }
}

/** Příjmení podle volby; osoba s jediným příjmením ho má vždy, ať je to které chce. */
export function shownSurname(p: Surnames): string {
  return nameMode.birth ? p.birth_surname || p.surname : p.surname || p.birth_surname;
}

/**
 * Druhé příjmení drobně u jména: „roz. Dvořáková“ (ukazuje se příjmení po sňatku),
 * nebo „provd. Nováková“ (ukazuje se rodné; u mužů „pozd. Dvořák“, provdaný muž nebývá).
 * Prázdné, když osoba druhé příjmení nemá.
 */
export function otherSurname(p: Surnames): { kind: "born" | "married" | "later"; name: string } | null {
  if (!p.surname || !p.birth_surname || p.surname === p.birth_surname) return null;
  if (!nameMode.birth) return { kind: "born", name: p.birth_surname };
  return { kind: p.sex === "Male" ? "later" : "married", name: p.surname };
}
