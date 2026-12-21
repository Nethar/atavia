// Typy životopisu (stejné jako v jádře: atavia_core::biography).
import type { PersonRef } from "$lib/types";
import { safeFileName as fileNameSafe } from "$lib/util";
import { nameMode } from "$lib/nameDisplay.svelte";

export interface BiographyOptions {
  sources: boolean;
  notes: boolean;
  roles: boolean;
  hide_living: boolean;
  /** Jména s rodným příjmením (volba Jména žen); bere se z ní, neukládá se. */
  birth_surnames?: boolean;
}

export interface BookOptions extends BiographyOptions {
  title: string;
  generations: number;
  /** Předkové místo potomků (čísla podle Kekuleho). */
  ancestors: boolean;
  photos: boolean;
  timeline: boolean;
  /** Každá generace na novou stránku. */
  generation_pages: boolean;
  /** ID u jmen; řídí se volbou seznamu osob, neukládá se. */
  ids?: boolean;
}

export interface TimelineItem {
  date: string;
  age: number | null;
  text: string;
  detail: string;
  own: boolean;
}

export interface SourceNote {
  number: number;
  text: string;
  url: string;
}

export interface Biography {
  person: PersonRef;
  title: string;
  paragraphs: string[];
  timeline: TimelineItem[];
  sources: SourceNote[];
  portrait: number | null;
  photos: number[];
  hidden: boolean;
}

/** Volby uložené mezi spuštěními (localStorage `biography`). */
export function loadOptions(): BookOptions {
  const defaults: BookOptions = {
    title: "",
    generations: 10,
    ancestors: false,
    photos: true,
    timeline: false,
    generation_pages: true,
    sources: true,
    notes: true,
    roles: true,
    hide_living: false,
  };
  try {
    return { ...defaults, ...JSON.parse(localStorage.getItem("biography") ?? "{}"), title: "" };
  } catch {
    return defaults;
  }
}

/** Jak se mají v životopisu a knize psát jména: podle volby Jména žen a ID podle seznamu osob. */
export function nameOptions(): { birth_surnames: boolean; ids: boolean } {
  let ids = false;
  try {
    ids = !!JSON.parse(localStorage.getItem("list") ?? "{}").showId;
  } catch {
    // bez uložené volby seznamu se ID neukazují
  }
  return { birth_surnames: nameMode.birth, ids };
}

export function storeOptions(o: BookOptions) {
  const { title: _title, birth_surnames: _b, ids: _i, ...rest } = o;
  localStorage.setItem("biography", JSON.stringify(rest));
}

/** Celý text životopisu (ke zkopírování a uložení). */
export function plainText(b: Biography, labels: { timeline: string; sources: string }): string {
  const out = [b.title, "", ...b.paragraphs.flatMap((p) => [p, ""])];
  if (b.timeline.length) {
    out.push(labels.timeline);
    for (const t of b.timeline) {
      const age = t.age === null ? "" : ` (${t.age})`;
      out.push(`${t.date}${age}  ${t.text}${t.detail ? ` – ${t.detail}` : ""}`);
    }
    out.push("");
  }
  if (b.sources.length) {
    out.push(labels.sources);
    for (const s of b.sources) out.push(`[${s.number}] ${s.text}${s.url ? ` – ${s.url}` : ""}`);
  }
  return out.join("\n").trim() + "\n";
}

export function safeFileName(name: string): string {
  return fileNameSafe(name, "Atavia", " ");
}
