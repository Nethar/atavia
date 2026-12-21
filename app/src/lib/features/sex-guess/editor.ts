// Odhad pohlaví ve formuláři osoby (PersonEditor): po dopsání jména nastaví neurčené
// pohlaví podle odhadu (guess.ts). Ruční volba pohlaví má vždy přednost a odhad pak
// už nic nemění. U nové osoby s předvyplněným příjmením upraví i jeho tvar (Doležal →
// Doležalová), pokud to dovolují pravidla příjmení v Nastavení a příjmení nikdo nepřepsal.
import { invoke } from "@tauri-apps/api/core";
import { femaleSurname, maleSurname } from "$lib/labels";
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
  /** Tvar příjmení změnil odhad (pro další odhad se bere mužský tvar). */
  let converted = false;

  return {
    chosen() {
      chosen = true;
    },
    surnameEdited() {
      surnameTouched = true;
      converted = false;
    },
    apply(data: PersonData, n: Name) {
      if (chosen || (data.sex !== null && !guessed)) return;
      const surname = converted ? maleSurname(n.surname) : n.surname;
      const sex = guessSex(n.given, surname, tree);
      if (sex === data.sex) return;
      data.sex = sex;
      guessed = sex !== null;
      if (!sex && converted) {
        n.surname = surname;
        converted = false;
      }
      if (!sex || surnameTouched || data.person || !surname.trim() || !loadSurnameRules().genderForms) return;
      const formed = sex === "Female" ? femaleSurname(surname) : maleSurname(surname);
      if (formed !== n.surname) {
        n.surname = formed;
        converted = sex === "Female";
      }
    },
  };
}
