// Co hromadné vyplnění udělá s jednou osobou. Pravidla jsou stejná jako v jádru
// (search/groups.rs, fill_people): náhled musí ukázat přesně to, co se pak stane.
import type { FillField } from "../search/api";

/** Dosavadní hodnoty údaje; osoby bez údaje a bez zámku v seznamu nejsou. */
export interface FieldValue {
  person: number;
  values: string[];
  locked: boolean;
}

/**
 * `fill` = doplní se, `replace` = dosavadní text se přepíše, `append` = přidá se další záznam,
 * `same` = už to tam je, `keep` = údaj má a doplňují se jen prázdné, `locked`, `living` = nevyplňuje se.
 */
export type Outcome = "fill" | "replace" | "append" | "same" | "keep" | "locked" | "living";
export const OUTCOMES: Outcome[] = ["fill", "replace", "append", "keep", "same", "locked", "living"];
/** Osoby, které se opravdu změní. */
export const CHANGES: Outcome[] = ["fill", "replace", "append"];

/** Údaje, kterých může mít osoba víc. */
export const isPeriod = (f: FillField) => f === "residence" || f === "education" || f === "occupation";
const notLiving = (f: FillField) => f === "death_place" || f === "burial_place";

export function outcome(field: FillField, text: string, onlyEmpty: boolean, living: boolean, now: FieldValue | undefined): Outcome {
  if (now?.locked) return "locked";
  if (living && notLiving(field)) return "living";
  if (!now?.values.length) return "fill";
  if (onlyEmpty) return "keep";
  if (now.values.includes(text.trim())) return "same";
  return isPeriod(field) ? "append" : "replace";
}
