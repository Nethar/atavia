// Typy přehledu Co mi v rodokmenu chybí (jádro: atavia_core::research::gaps).
import type { PersonRef } from "$lib/types";
import type { Archive } from "../online-search/types";

export interface GenerationStat {
  generation: number;
  /** Kolik míst jde obsadit (bez míst nad otcem zapsaným jako neznámý). */
  expected: number;
  known: number;
  /** Kolik míst obsadil předek, který už ve vývodu je (ztráta předků). */
  repeated: number;
  /** Místa, která obsadit nejde: „otec neznámý“ a všichni nad ním. */
  closed: number;
  /** Chybějící rodiče předků, které už známe. */
  remaining: number;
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
  /** Všechny generace, ve kterých je (opakovaný předek jich může mít víc). */
  generations: number[];
  missing_father: boolean;
  missing_mother: boolean;
  birth_year: number | null;
  place: string;
  archive: Archive | null;
}

/** Předek bez pramene u události, nebo se zápisem bez obrázku. */
export interface SourceGap {
  person: PersonRef;
  /** Svazek a druhý z partnerů (jen u svatby). */
  family: number | null;
  partner: PersonRef | null;
  /** Pramen je zapsaný obecně u celé osoby. */
  general: boolean;
  /** Druhy událostí se zápisem bez obrázku; prázdný text = zápis u celé osoby. */
  records: string[];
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
  no_birth_source: SourceGap[];
  no_marriage_source: SourceGap[];
  no_death_source: SourceGap[];
  no_source_image: SourceGap[];
}

/** Seznamy osob, kterým chybí údaj. */
export const PERSON_LISTS = ["no_birth_date", "no_birth_place", "no_death_date", "no_sources"] as const;
/** Seznamy podle pramenů u jednotlivých událostí. */
export const SOURCE_LISTS = ["no_birth_source", "no_marriage_source", "no_death_source", "no_source_image"] as const;
export const GAP_LISTS = ["ends", "repeated", ...PERSON_LISTS, ...SOURCE_LISTS] as const;

export type PersonList = (typeof PERSON_LISTS)[number];
export type SourceList = (typeof SOURCE_LISTS)[number];
export type GapList = (typeof GAP_LISTS)[number];
