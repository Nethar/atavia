// Typy a popisky pro hledání, skupiny, hromadné operace a kontrolu rodokmenu
// (příkazy v src-tauri/src/features/search.rs).
import type { PersonRef } from "$lib/types";
import { eventLabel } from "$lib/labels";
import { tx } from "./texts";
import { errorText } from "$lib/util";

export type TextField =
  | "given" | "surname" | "birth_surname" | "titles" | "ident"
  | "birth_place" | "baptism_place" | "godparents" | "death_place" | "burial_place" | "death_cause"
  | "midwife" | "baptized_by" | "confirmed_by" | "last_rites" | "buried_by" | "event_note"
  | "marriage_place" | "officiant" | "witnesses"
  | "residence" | "education" | "occupation"
  | "religion" | "nationality" | "citizenship" | "contacts" | "custom" | "notes" | "registry"
  | "event_place" | "citations" | "media" | "dates";

export type DateField = "birth" | "baptism" | "death" | "burial" | "marriage" | "divorce";
export type DateMode = "exact" | "between" | "after" | "before";

export interface HitMatch {
  field: string;
  value: string;
}
export interface SearchHit {
  person: PersonRef;
  matches: HitMatch[];
}
export interface SearchResult {
  hits: SearchHit[];
  total: number;
}

/** Nález při psaní v rychlém skoku (příkaz `quick_search`): osoba a úryvky údajů. */
export interface QuickHit {
  person: number;
  matches: { field: string; text: string }[];
}

/** Pole pro hledání slov po skupinách (jako ve formuláři Ancestry 1). */
export const TEXT_FIELDS: { group: string; fields: TextField[] }[] = [
  { group: "name", fields: ["given", "surname", "birth_surname", "titles", "ident"] },
  { group: "lifeEvents", fields: ["birth_place", "midwife", "baptism_place", "baptized_by", "godparents", "confirmed_by", "death_place", "death_cause", "last_rites", "burial_place", "buried_by", "event_place", "event_note", "dates"] },
  { group: "marriage", fields: ["marriage_place", "officiant", "witnesses"] },
  { group: "life", fields: ["residence", "education", "occupation", "religion", "nationality", "citizenship"] },
  { group: "other", fields: ["contacts", "custom", "notes", "registry", "citations", "media"] },
];

export const ALL_TEXT_FIELDS: TextField[] = TEXT_FIELDS.flatMap((g) => g.fields);

export const DATE_FIELDS: DateField[] = ["birth", "baptism", "death", "burial", "marriage", "divorce"];

/** Název pole; u nalezeného data je kódem druh události. */
export const fieldLabel = (code: string) => tx().fields[code] ?? eventLabel(code);

// ── Skupiny ──

export interface GroupInfo {
  id: number;
  name: string;
  members: number;
  /** Počet uzamčených členů. */
  locked: number;
}

export type Expand = "ancestors" | "descendants" | "partners" | "siblings";
export const EXPANDS: Expand[] = ["ancestors", "descendants", "partners", "siblings"];

export type GroupFill = "men" | "women" | "invert" | { surname_starts: string } | { relatives: Expand };

export type FillField =
  | "birth_place" | "death_place" | "burial_place"
  | "residence" | "education" | "occupation"
  | "religion" | "nationality" | "citizenship";

export const FILL_FIELDS: FillField[] = [
  "birth_place", "death_place", "burial_place",
  "residence", "education", "occupation",
  "religion", "nationality", "citizenship",
];

export interface FillReport {
  changed: number;
  skipped_locked: number;
  skipped_living: number;
  skipped_filled: number;
}

// ── Kontrola rodokmenu ──

export interface TreeIssue {
  person: PersonRef;
  kind: "date" | "life" | "parents" | "union" | "name" | "duplicate" | "living" | "cycle";
  message: string;
  /** Uzamčenou osobu nejde hromadně opravit. */
  locked: boolean;
}

/** Výsledek hromadného odškrtnutí „žijící“. */
export interface NotLivingReport {
  changed: number;
  skipped_locked: number;
}

export const ISSUE_KINDS: TreeIssue["kind"][] = ["date", "life", "living", "parents", "union", "name", "duplicate", "cycle"];

export { errorText };

export function fold(s: string): string {
  return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[łŁ]/g, "l").toLowerCase();
}
