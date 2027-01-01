// Typy životopisu (stejné jako v jádře: atavia_core::biography).
import type { PersonRef } from "$lib/types";
import { listShowsIds, safeFileName as fileNameSafe } from "$lib/util";
import { nameMode } from "$lib/nameDisplay.svelte";

export interface BiographyOptions {
  sources: boolean;
  notes: boolean;
  roles: boolean;
  hide_living: boolean;
  /** Jména s rodným příjmením (volba Jména žen); bere se z ní, neukládá se. */
  birth_surnames?: boolean;
}

/** Koho kniha rodu obsahuje kromě výchozí osoby; `everyone` jsou všechny osoby podle abecedy. */
export type BookDirection = "descendants" | "ancestors" | "both" | "everyone";

/** Kroky vytváření PDF pro ukazatel postupu. */
export type BookStep = "people" | "images" | "pages" | "write";

/** Jak velká kniha bude; strany a velikost souboru v bajtech jsou odhad. */
export interface BookEstimate { people: number; pages: number; bytes: number; compact: boolean }

export interface BookOptions extends BiographyOptions {
  title: string;
  generations: number;
  /** Potomci (čísla podle d'Abovilla), předci (podle Kekuleho), obojí, nebo všichni podle abecedy. */
  direction: BookDirection;
  /** Portrét u životopisu. */
  portraits: boolean;
  /** Další fotografie osoby (kromě portrétu). */
  photos: boolean;
  timeline: boolean;
  /** Každá generace na novou stránku. */
  generation_pages: boolean;
  /** Snímky vložené k pramenům za životopisem. */
  scans: boolean;
  /** Ze snímku jen označený zápis (jinak celá stránka s červeným rámečkem). */
  scan_crop: boolean;
  /** Všechny obrázky zápisu; jinak jen hlavní (označené, jinak výřez, jinak první). */
  scan_all: boolean;
  /** ID u jmen; řídí se volbou seznamu osob, neukládá se. */
  ids?: boolean;
}

export interface TimelineItem {
  date: string;
  /** „44“, u neúplného data třeba „35–44“. */
  age: string | null;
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
    direction: "descendants",
    portraits: true,
    photos: true,
    timeline: false,
    generation_pages: true,
    sources: true,
    scans: false,
    scan_crop: true,
    scan_all: false,
    notes: true,
    roles: true,
    hide_living: false,
  };
  try {
    // dřívější verze ukládaly místo směru jen volbu předků (`ancestors`)
    const { ancestors, ...saved } = JSON.parse(localStorage.getItem("biography") ?? "{}");
    // a portréty s fotografiemi měly společnou volbu (`photos`)
    const portraits = saved.portraits ?? saved.photos ?? defaults.portraits;
    return { ...defaults, ...(ancestors ? { direction: "ancestors" } : {}), ...saved, portraits, title: "" };
  } catch {
    return defaults;
  }
}

/** Počet generací v rozumných mezích, i když je políčko prázdné. */
export const generationCount = (o: BookOptions) => Math.max(1, Math.min(50, Math.round(o.generations || 1)));

/** Jak se mají v životopisu a knize psát jména: podle volby Jména žen a ID podle seznamu osob. */
export function nameOptions(): { birth_surnames: boolean; ids: boolean } {
  return { birth_surnames: nameMode.birth, ids: listShowsIds() };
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
      // další řádky poznámky odsazené pod svou událostí
      const detail = t.detail.replaceAll("\n", "\n    ");
      out.push(`${t.date}${age}  ${t.text}${detail ? ` – ${detail}` : ""}`);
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

/** Odpověď příkazu `family_book_pages`: bajt „kniha pokračuje“, pak u každé stránky délka a PNG. */
export function splitPages(data: ArrayBuffer): { pages: Uint8Array<ArrayBuffer>[]; more: boolean } {
  const view = new DataView(data);
  const pages: Uint8Array<ArrayBuffer>[] = [];
  let at = 1;
  while (at < data.byteLength) {
    const length = view.getUint32(at, true);
    pages.push(new Uint8Array(data, at + 4, length));
    at += 4 + length;
  }
  return { pages, more: view.getUint8(0) === 1 };
}
