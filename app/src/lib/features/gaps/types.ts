// Typy přehledu Co mi v rodokmenu chybí (jádro: atavia_core::research::gaps).
import type { PersonRef } from "$lib/types";
import type { Archive } from "../online-search/types";

export interface GenerationStat {
  generation: number;
  expected: number;
  known: number;
  /** Kolik míst obsadil předek, který už ve vývodu je (ztráta předků). */
  repeated: number;
}

/** Předek, který je ve vývodu víckrát (jen první osoba opakované větve). */
export interface RepeatedAncestor {
  person: PersonRef;
  slots: number;
  generation: number;
}

export interface LineEnd {
  person: PersonRef;
  generation: number;
  missing_father: boolean;
  missing_mother: boolean;
  birth_year: number | null;
  place: string;
  archive: Archive | null;
}

export interface TreeGaps {
  root: PersonRef;
  generations: GenerationStat[];
  ancestors: number;
  ends: LineEnd[];
  repeated: RepeatedAncestor[];
  no_birth_date: PersonRef[];
  no_birth_place: PersonRef[];
  no_death_date: PersonRef[];
  no_sources: PersonRef[];
  /** Kolik knih se kvůli osobě prošlo a kolik jich zbývá (jen osoby, které něco zapsané mají). */
  searches: Record<number, { done: number; todo: number }>;
}

export type GapList = "ends" | "repeated" | "no_birth_date" | "no_birth_place" | "no_death_date" | "no_sources";
export const GAP_LISTS: GapList[] = ["ends", "repeated", "no_birth_date", "no_birth_place", "no_death_date", "no_sources"];
