// Typy videa z rodokmenu (odpovídají atavia_core::video) a volby okna.
import { safeFileName as fileNameSafe } from "$lib/util";

export type Sex = "Male" | "Female" | "Unknown";
export type LivingMode = "first_name" | "hide" | "show";
export type Concept = "tree" | "life" | "journey" | "facts" | "anniversary";
/** Co se ukládá: animované video, nebo jeden obrázek. */
export type Output = "video" | "image";
/** Hudba k videu: žádná, nebo jedna z generovaných skladeb. */
export type Music = "none" | "box" | "pad" | "piano";
export type Format = "916" | "45" | "11" | "169";

export interface VideoPerson {
  id: number;
  name: string;
  sex: Sex;
  birth: number | null;
  death: number | null;
  hidden: boolean;
  portrait: number | null;
}

export interface LifeItem {
  year: number;
  kind: string;
  text: string;
  detail: string;
}

export interface LifePhoto {
  id: number;
  year: number | null;
  /** Název fotky (pro výběr fotek). */
  title: string;
}

export interface JourneyStop {
  year: number;
  person: number;
  name: string;
  kind: string;
  place: string;
  lat: number;
  lon: number;
  from: number | null;
}

export interface NamedNumber {
  name: string;
  value: number;
}

export interface TreeFacts {
  people: number;
  generations: number;
  families: number;
  places: number;
  surnames: number;
  earliest: NamedNumber | null;
  male_name: NamedNumber | null;
  female_name: NamedNumber | null;
  longest: NamedNumber | null;
  most_children: NamedNumber | null;
}

/** Potomek a pořadí jeho rodiče v předchozí generaci (u dětí osoby 0 = osoba sama). */
export interface VideoDescendant {
  person: VideoPerson;
  parent: number;
}

export interface VideoData {
  person: VideoPerson;
  ancestors: (VideoPerson | null)[][];
  ancestor_count: number;
  /** Potomci po generacích (jen když se o ně okno řekne). */
  descendants: VideoDescendant[][];
  descendant_count: number;
  life: LifeItem[];
  photos: LifePhoto[];
  journey: JourneyStop[];
  /** Kolik míst událostí předků nemá souřadnice. */
  journey_missing: number;
  facts: TreeFacts;
}

export const CONCEPTS: Concept[] = ["tree", "life", "journey", "facts", "anniversary"];
export const OUTPUTS: Output[] = ["video", "image"];
export const FORMATS: Format[] = ["916", "45", "11", "169"];
export const LIVING_MODES: LivingMode[] = ["first_name", "hide", "show"];

/** Rozměry videa v pixelech. */
export const SIZES: Record<Format, [number, number]> = {
  "916": [1080, 1920],
  "45": [1080, 1350],
  "11": [1080, 1080],
  "169": [1920, 1080],
};

export const MUSIC: Music[] = ["none", "box", "pad", "piano"];

export const FPS = 30;

export interface VideoOptions {
  output: Output;
  concept: Concept;
  format: Format;
  generations: number;
  /** Rodokmen roste k potomkům místo k předkům. */
  descendants: boolean;
  living: LivingMode;
  signature: boolean;
  music: Music;
}

const KEY = "atavia.video";

export function loadOptions(): VideoOptions {
  const d: VideoOptions = { output: "video", concept: "tree", format: "916", generations: 5, descendants: false, living: "first_name", signature: true, music: "none" };
  try {
    const s = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return {
      output: OUTPUTS.includes(s.output) ? s.output : d.output,
      concept: CONCEPTS.includes(s.concept) ? s.concept : d.concept,
      format: FORMATS.includes(s.format) ? s.format : d.format,
      generations: Number.isInteger(s.generations) && s.generations >= 1 && s.generations <= 12 ? s.generations : d.generations,
      descendants: s.descendants === true,
      living: LIVING_MODES.includes(s.living) ? s.living : d.living,
      signature: typeof s.signature === "boolean" ? s.signature : d.signature,
      music: MUSIC.includes(s.music) ? s.music : d.music,
    };
  } catch {
    return d;
  }
}

export function storeOptions(o: VideoOptions) {
  try {
    localStorage.setItem(KEY, JSON.stringify(o));
  } catch {
    // nastavení okna není důležité
  }
}

/** Název souboru bez znaků, které systémy nesnesou. */
export function safeFileName(s: string): string {
  return fileNameSafe(s, "video");
}
