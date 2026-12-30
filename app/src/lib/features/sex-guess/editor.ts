// Odhad pohlaví ve formuláři osoby (PersonEditor): po dopsání jména nastaví neurčené
// pohlaví podle odhadu (guess.ts). Ruční volba pohlaví má vždy přednost a odhad pak
// už nic nemění. Nová dcera nebo sestra dostane předvyplněné příjmení rodiny jako rodné
// („rozená“, v ženském tvaru Doležal → Doležalová, dovolují-li to pravidla příjmení
// v Nastavení); hlavní příjmení zůstane prázdné pro příjmení po sňatku.
import { invoke } from "@tauri-apps/api/core";
import { emptyName } from "$lib/edit";
import type { Name, PersonData } from "$lib/types";
import { knownFemaleSurname } from "../surname-rules/forms";
import { loadSurnameRules } from "../surname-rules/rules";
import { guessSex, type TreeSexes } from "./guess";

export function createSexGuess() {
  let tree: TreeSexes = {};
  invoke<TreeSexes>("given_name_sexes")
    .then((m) => (tree = m))
    .catch(() => {});
  /** Pohlaví zvolil uživatel. */
  let chosen = false;
  /** Současné pohlaví je z odhadu (další úprava jména ho může změnit). */
  let guessed = false;
  /** Uživatel příjmení upravil: předvyplněné příjmení se už nepřesouvá. */
  let surnameTouched = false;
  /** Předvyplněné příjmení přesunuté do rodného (pro vrácení, když už nejde o ženu). */
  let moved: { surname: string; birth: Name } | null = null;

  /** Žena: předvyplněné příjmení do rodného, jinak vrátit zpět. */
  function placeSurname(data: PersonData, n: Name) {
    if (data.sex !== "Female") {
      if (moved) {
        const i = data.names.indexOf(moved.birth);
        if (i > 0) data.names.splice(i, 1);
        n.surname = moved.surname;
        moved = null;
      }
      return;
    }
    if (moved || surnameTouched || data.person || !n.surname.trim()) return;
    if (data.names.some((x, i) => i > 0 && x.kind === "Birth")) return;
    const surname = n.surname;
    const birth = { ...emptyName("Birth"), surname: loadSurnameRules().genderForms ? knownFemaleSurname(surname) : surname };
    data.names.push(birth);
    // proxy objektu ve stavu formuláře, aby šel při vrácení najít
    moved = { surname, birth: data.names[data.names.length - 1] };
    n.surname = "";
  }

  return {
    /** Uživatel zvolil pohlaví sám. */
    chosen(data: PersonData) {
      chosen = true;
      // až po zápisu zvolené hodnoty do data.sex (bind:group)
      queueMicrotask(() => {
        const n = data.names[0];
        if (n?.kind === "Primary") placeSurname(data, n);
      });
    },
    surnameEdited() {
      surnameTouched = true;
      moved = null;
    },
    apply(data: PersonData, n: Name) {
      if (chosen || (data.sex !== null && !guessed)) return;
      const sex = guessSex(n.given, moved?.surname ?? n.surname, tree);
      if (sex === data.sex) return;
      data.sex = sex;
      guessed = sex !== null;
      placeSurname(data, n);
    },
  };
}
