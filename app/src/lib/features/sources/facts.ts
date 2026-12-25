// Údaje, které může zápis dokládat: popis do okna „Zápis z pramene“ a skládání názvu dokumentu.
import { eventLabel } from "$lib/labels";
import type { Citation, PersonRef, RecordTarget } from "$lib/types";
import { MAIN_FIELD } from "../person-fields/periods";
import { tx } from "./texts";

export interface Fact {
  /** `null` = osoba obecně. */
  kind: string | null;
  date: string;
  place: string;
  description: string;
}

/** Údaj z formuláře, ve kterém se zápis zadává. */
export interface OwnFact extends Fact {
  key: string;
  /** Údaj, u kterého se okno otevřelo. */
  here: boolean;
  checked: boolean;
  /** Zápisy, které u údaje už jsou. */
  citations: Citation[];
}

/** Údaje jedné osoby z jádra (`record_targets`). */
export interface RecordGroup {
  person: PersonRef;
  relation: "self" | "father" | "mother" | "parent" | "other";
  locked: boolean;
  items: (Fact & { event: number | null; checked: boolean; main: boolean })[];
}

/** Klíč údaje, u kterého se okno otevřelo. */
export const HERE = "here";

export const targetKey = (t: RecordTarget) => (t.event ? `e${t.event}` : `p${t.person}`);

/** „Narození 12.3.1885“, „Povolání: rolník“. */
export function factLabel(f: Fact): string {
  if (f.kind === null) return tx().generalFact;
  const label = eventLabel(f.kind) || f.kind;
  const main = MAIN_FIELD[f.kind];
  const text = main ? f[main].trim() : "";
  if (text) return `${label}: ${text}${f.date ? ` (${f.date})` : ""}`;
  return [label, f.date].filter(Boolean).join(" ");
}

export const yearOf = (date: string) => /\d{4}/.exec(date)?.[0] ?? "";

/** Druhy událostí, podle kterých se k dokumentu doplní rok. */
const DOCUMENT_EVENTS: Record<string, string[]> = {
  birth: ["birth", "baptism"],
  baptism: ["baptism", "birth"],
  marriage: ["marriage"],
  death: ["death", "burial"],
  obituary: ["death", "burial"],
};
export const DOCUMENT_KINDS = ["birth", "baptism", "marriage", "death", "obituary", "letter"] as const;

/** Rok dokumentu: z události, které se týká, jinak z prvního údaje s rokem. */
export function documentYear(kind: string | null, facts: Fact[]): string {
  const wanted = DOCUMENT_EVENTS[kind ?? ""] ?? [];
  const best = wanted.flatMap((k) => facts.filter((f) => f.kind === k)).find((f) => yearOf(f.date));
  return yearOf((best ?? (kind === "letter" ? undefined : facts.find((f) => yearOf(f.date))))?.date ?? "");
}

/** „Rodný list, Jindřich Dvořák 1885“. */
export function documentTitle(kind: string, who: string, year: string): string {
  return [kind, [who, year].filter(Boolean).join(" ")].filter(Boolean).join(", ");
}
