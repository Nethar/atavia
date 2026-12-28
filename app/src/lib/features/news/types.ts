// Data okna Co přibylo (jádro: atavia_core::research::news).
import type { PersonRef } from "$lib/types";
import type { EvidenceFact } from "../evidence/evidence";

/** Přibyl zápis, dosud neznámý údaj, nebo údaj přestal být k ověření. */
export type Gain = "record" | "filled" | "verified";
export type NewsFact = EvidenceFact & { gain: Gain | null };

export interface NewsNode {
  person: PersonRef;
  /** Dítě, nad kterým osoba stojí; null u výchozí osoby. */
  child: number | null;
  mother: boolean;
  /** `joined`: v rodokmenu už byla, ale až teď je mezi předky. */
  status: "known" | "new" | "joined";
  /** Rodič označený jako neověřený. */
  unverified: boolean;
  parent_verified: boolean;
  birth: NewsFact;
  death: NewsFact;
  /** Děti, přes které je osoba předkem, je-li jich víc. */
  through: string[];
}

export interface NewsOther {
  person: PersonRef;
  new: boolean;
  birth: Gain | null;
  death: Gain | null;
  marriage: Gain | null;
}

export interface NewsSummary { ancestors: number; people: number; records: number; facts: number }

export interface News {
  summary: NewsSummary;
  nodes: NewsNode[];
  /** Svatby rodičů dítěte `child`. */
  unions: { child: number; marriage: NewsFact }[];
  others: NewsOther[];
}

export interface NewsReport {
  /** Čas porovnávané zálohy „RRRR-MM-DD HH:MM:SS“ (UTC). */
  since: string;
  /** Tak stará záloha není, porovnalo se s nejstarší. */
  shorter: boolean;
  news: News;
}
