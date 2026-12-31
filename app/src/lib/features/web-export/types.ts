// Typy pro export webu a tabulky (odpovídají atavia_core::web).
import { safeFileName as fileNameSafe } from "$lib/util";

/** Výběr osob podle skupin. */
export interface Selection {
  groups_only: string[];
  groups_hide: string[];
}

export const emptySelection = (): Selection => ({ groups_only: [], groups_hide: [] });

/** Načte uložené nastavení exportu (pamatuje se mezi spuštěními). */
export function loadSettings<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? { ...fallback, ...JSON.parse(raw) } : fallback;
  } catch {
    return fallback;
  }
}

export function saveSettings(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    /* nastavení se jen nezapamatuje */
  }
}

/** Náhodná sůl hesla webu (16 bajtů šestnáctkově). */
export function newSalt(): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
}

/** Název souboru bez znaků, které systémy nepovolují. */
export function safeFileName(name: string, fallback = "Rodokmen"): string {
  return fileNameSafe(name, fallback);
}

// ── export webu (atavia_core::web::site) ──

export type Hide = "never" | "living" | "always";
export type Field = string;
export type Theme = "classic" | "garden" | "chronicle" | "brick" | "night";
export type MapProvider = "mapy_cz" | "google" | "open_street_map" | "none";

/** Kdo na web patří podle hlavní osoby; bez ní platí všichni. */
export type Scope = "everyone" | "ancestors" | "family";

export interface Privacy {
  rules: { field: Field; hide: Hide }[];
  omit_living: boolean;
}

export interface Sections {
  hierarchy: boolean;
  table: boolean;
  places: boolean;
  /** Mapa míst na stránce míst (místa se souřadnicemi). */
  map: boolean;
  statistics: boolean;
  photos: boolean;
  documents: boolean;
  files: boolean;
  tree: boolean;
}

export interface SiteOptions {
  title: string;
  intro: string;
  author: string;
  theme: Theme;
  selection: Selection;
  privacy: Privacy;
  assume_dead_after_100: boolean;
  main_person: number | null;
  scope: Scope;
  maps: MapProvider;
  sections: Sections;
  person_tree: boolean;
  /** Snímky pramenů s přepisem na stránkách osob a svazků. */
  source_scans: boolean;
  /** Seznam pramenů, i bez snímků, na konci stránek osob a svazků. */
  source_list: boolean;
  birth_surnames: boolean;
  /** Stránka Místa jen s obcemi (adresy pod svou obcí). */
  places_towns: boolean;
}

export interface WebExportChoices {
  profiles: { id: string; label: string; privacy: Privacy }[];
  fields: { id: Field; label: string }[];
  themes: { id: Theme; label: string }[];
}

export interface SiteSummary {
  people: number;
  living: number;
  /** Fotky, dokumenty a soubory. */
  media: number;
  /** Portréty (řídí je soukromí, ne části webu). */
  portraits: number;
  pages: number;
  /** Zápisy se snímkem pramene (0, když se na web nedávají). */
  scans: number;
  /** Osoby se seznamem pramenů (jen když se na web dává). */
  sourced: number;
}

/** Odhad velikosti webu v jednom souboru (bajty), bez hesla a s heslem. */
export interface SingleSize {
  open: number;
  protected: number;
}

/** Odhad zaokrouhlený na dvě platné číslice, přesnější není. */
export function roughly(bytes: number): number {
  const unit = 10 ** Math.max(0, Math.floor(Math.log10(Math.max(1, bytes))) - 1);
  return Math.round(bytes / unit) * unit;
}

export interface WebExportResult {
  people: number;
  media: number;
  portraits: number;
  index: string | null;
}

/** Co je ve složce vybrané pro web. */
export interface SaveTarget {
  /** Jsou v ní cizí soubory, je potřeba se zeptat. */
  ask: boolean;
  /** Cizí soubory se stejným jménem, jaké mají soubory webu. */
  overwrites: string[];
  /** Nová podsložka, kam web uložit místo toho. */
  subfolder: string;
}

/** Česky skloňovaný počet (1 osoba, 2 osoby, 5 osob). */
export function count(n: number, one: string, few: string, many: string): string {
  return `${n} ${n === 1 ? one : n >= 2 && n <= 4 ? few : many}`;
}

/** Kroky ukládání webu pro ukazatel postupu. */
export type SaveStep = "pages" | "media" | "encrypt" | "pack" | "write";
