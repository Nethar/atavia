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

export interface HitMatch {
  field: string;
  value: string;
}
export interface SearchHit {
  person: PersonRef;
  matches: HitMatch[];
  /** Události v hledaných letech. */
  years: HitMatch[];
}
/** Odpověď příkazu `detail_search`. */
export interface SearchResult {
  /** První osoby i s údaji, podle příjmení. */
  hits: SearchHit[];
  /** Všechny nalezené osoby. */
  ids: number[];
  /** Kolik osob se našlo bez filtru. */
  everywhere: number;
  /** Kolik osob má nález v jednotlivých údajích. */
  counts: [TextField, number][];
}

/** Události, podle kterých jde zúžit hledaná léta. */
export const YEAR_EVENTS = ["birth", "baptism", "confirmation", "marriage", "divorce", "residence", "education", "occupation", "death", "burial"];

/** Nález při psaní v rychlém skoku (příkaz `quick_search`): osoba a úryvky údajů. */
export interface QuickHit {
  person: number;
  matches: { field: string; text: string }[];
}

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
