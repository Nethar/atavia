import { shownSurname } from "$lib/nameDisplay.svelte";
// Prameny otevřeného rodokmenu a osoby pro propojení kmotrů a svědků.
// Sdílí je formulář osoby, karta osoby a správa pramenů; obnovuje je SourcesSync.
import { invoke } from "@tauri-apps/api/core";
import type { PersonSummary } from "$lib/types";

export interface SourceData {
  title: string;
  author: string;
  repository: string;
  call_number: string;
  url: string;
  note: string;
}

export interface SourceInfo extends SourceData {
  id: number;
  /** Kolikrát je pramen citovaný. */
  citations: number;
}

export interface SourceUse {
  people: { id: number; name: string }[];
  event_kind: string | null;
  date: string;
  page: string;
}

export const sourcesState = $state({
  list: [] as SourceInfo[],
  people: [] as PersonSummary[],
});

export function emptySource(): SourceData {
  return { title: "", author: "", repository: "", call_number: "", url: "", note: "" };
}

/** Znovu načte seznam pramenů (po úpravě rodokmenu). */
export async function reloadSources(): Promise<void> {
  try {
    sourcesState.list = await invoke<SourceInfo[]>("sources_list");
  } catch {
    sourcesState.list = [];
  }
}

export function sourceById(id: number): SourceInfo | undefined {
  return sourcesState.list.find((s) => s.id === id);
}

/** Krátký popis pramene do seznamů: název, archiv a signatura. */
export function sourceLabel(s: SourceData | undefined): string {
  if (!s) return "?";
  const where = [s.repository, s.call_number].filter(Boolean).join(", ");
  return where ? `${s.title} (${where})` : s.title;
}

/** Jméno osoby pro propojení (příjmení a jméno jako v seznamu). */
export function personName(id: number | null | undefined): string {
  const p = sourcesState.people.find((x) => x.id === id);
  if (!p) return "";
  return [p.given, shownSurname(p)].filter(Boolean).join(" ");
}

/** Bezpečný odkaz (jen http a https) pro otevření v prohlížeči. Adresa bez začátku
 *  (www.seznam.cz, badatelna.eu/matriky) se otevře s https://; uložená hodnota se nemění. */
export function safeUrl(url: string): string | null {
  const u = url.trim();
  if (/^https?:\/\/\S+$/i.test(u)) return u;
  if (/^[a-z0-9-]+(\.[a-z0-9-]+)*\.[a-z]{2,}(:\d+)?([/?#]\S*)?$/i.test(u)) return `https://${u}`;
  return null;
}
