// Odhad pohlaví ve formuláři osoby (PersonEditor): po dopsání jména nastaví neurčené
// pohlaví podle odhadu (guess.ts). Ruční volba pohlaví má vždy přednost a odhad pak
// už nic nemění. U nové osoby s předvyplněným příjmením upraví i jeho tvar (Doležal →
// Doležalová), pokud to dovolují pravidla příjmení v Nastavení a příjmení nikdo nepřepsal.
import { invoke } from "@tauri-apps/api/core";
import { femaleSurname } from "$lib/labels";
import type { Name, PersonData } from "$lib/types";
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
  /** Uživatel příjmení upravil: jeho tvar se už nemění. */
  let surnameTouched = false;
  /** Předvyplněné příjmení před převodem na ženský tvar (null = nepřevedeno). */
  let original: string | null = null;

  return {
    chosen() {
      chosen = true;
    },
    surnameEdited() {
      surnameTouched = true;
      original = null;
    },
    apply(data: PersonData, n: Name) {
      if (chosen || (data.sex !== null && !guessed)) return;
      const surname = original ?? n.surname;
      const sex = guessSex(n.given, surname, tree);
      if (sex === data.sex) return;
      data.sex = sex;
      guessed = sex !== null;
      if (original !== null && sex !== "Female") {
        // odhad už není žena: vrátí se předvyplněný tvar
        n.surname = original;
        original = null;
        return;
      }
      if (sex !== "Female" || surnameTouched || data.person || !surname.trim() || !loadSurnameRules().genderForms) return;
      const formed = femaleSurname(surname);
      if (formed !== n.surname) {
        original = n.surname;
        n.surname = formed;
      }
    },
  };
}
