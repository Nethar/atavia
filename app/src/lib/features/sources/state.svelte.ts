import { shownSurname } from "$lib/nameDisplay.svelte";
// Prameny otevřeného rodokmenu a osoby pro propojení kmotrů a svědků.
// Sdílí je formulář osoby, karta osoby a správa pramenů; obnovuje je SourcesSync.
import { getContext, setContext } from "svelte";
import { invoke } from "@tauri-apps/api/core";
import { tx } from "./texts";
import type { Citation, Edited, ImageFrame, PersonRef, PersonSummary, SourceSearch } from "$lib/types";
import type { SameMedia } from "../media/api";

/** Co pramen zaznamenává: druhy zápisů (`birth`, `marriage`, `death`), roky a obce. */
export interface SourceScope {
  kinds: string[];
  from: number | null;
  to: number | null;
  places: string[];
  /** Svazek knihy („XIX“). */
  volume: string;
}

export interface SourceData {
  title: string;
  author: string;
  repository: string;
  call_number: string;
  url: string;
  note: string;
  scope: SourceScope;
  /** Druh jednotlivého dokumentu („Rodný list“); u knihy a jiných pramenů prázdný. */
  document: string;
}

export interface SourceInfo extends SourceData {
  id: number;
  /** Kolikrát je pramen citovaný. */
  citations: number;
  /** Kolik různých zápisů to je (sdílený zápis se počítá jednou). */
  records: number;
  /** Rozsah odhadnutý z citací. */
  inferred: SourceScope;
  /** Strana poslední citace. */
  last_page: string;
  /** Zápisy, u kterých zatím není kniha (není to skutečný pramen, nejde upravit ani vybrat). */
  unsorted: boolean;
}

/** Údaje poznané v textu zkopírovaném z webu archivu (název se skládá z rozsahu). */
export interface ArchiveRecord {
  /** `opava`, `hradec` */
  archive: string;
  data: SourceData;
  /** Pramen, který už v rodokmenu nejspíš je. */
  existing: number | null;
  /** Rejstřík (index), ne matrika. */
  index: boolean;
  /** Číslo snímku, když je zkopírovaná stránka se snímkem. */
  image: number | null;
}

/** Pramen a snímek z názvu souboru staženého z webu archivu (`source_from_image_name`). */
export interface ImageName {
  data: SourceData;
  index: boolean;
  /** Číslo snímku. */
  image: number | null;
  /** Údajů je dost na založení pramene. */
  complete: boolean;
  existing: number | null;
}

/** Pramen a strana z prvního řádku přepisu zápisu. */
export interface CitationHeader {
  title: string;
  call_number: string;
  page: string;
  repository: string;
  /** Inventární číslo vedle signatury. */
  note: string;
  /** Kniha, která už v rodokmenu je. */
  existing: number | null;
}

/** Událost, ke které se hledá pramen (i neuložená z formuláře). */
export interface EventQuery {
  kind: string;
  date: string;
  place: string;
}

/** Prameny k události: které sedí a které byly naposledy použité. */
export interface Suggestions {
  fits: number[];
  recent: number[];
}

export const SCOPE_KINDS = ["birth", "marriage", "death"] as const;

export function emptyScope(): SourceScope {
  return { kinds: [], from: null, to: null, places: [], volume: "" };
}

export function isEmptyScope(s: SourceScope | undefined): boolean {
  return !s || (!s.kinds.length && s.from == null && s.to == null && !s.places.length && !s.volume.trim());
}

/** Prameny vhodné k události. Při chybě (třeba zavřený rodokmen) nic nenabídne. */
export async function suggest(events: EventQuery[]): Promise<Suggestions[]> {
  try {
    return await invoke<Suggestions[]>("sources_suggest", { events });
  } catch {
    return events.map(() => ({ fits: [], recent: [] }));
  }
}

/** Začátek strany z minulé citace pramene, ke kterému se dopíše jen číslo
 *  („fol. 23“ → „fol. “, „pag. 75, snímek 79“ → „pag. “). Bez čísla nic. */
export function pagePrefix(page: string): string {
  const m = /^\s*([^\d]*?)\s*\d/.exec(page);
  if (!m || !m[1].trim()) return "";
  return m[1].trimEnd() + " ";
}

export interface SourceUse {
  people: { id: number; name: string }[];
  event_kind: string | null;
  date: string;
  page: string;
  url: string;
  /** Fotky u zápisu a označené části. */
  images: number[];
  frames: ImageFrame[];
  /** Přepis zápisu nebo poznámka k citaci. */
  note: string;
  /** Id citace. */
  citation: number;
  /** Sdílený zápis; null = samostatný. */
  share: number | null;
}

/** Osoba, kvůli které se kniha procházela nebo ji zbývá projít. */
export interface SearchUse extends SourceSearch {
  person: PersonRef;
}

export const sourcesState = $state({
  list: [] as SourceInfo[],
  people: [] as PersonSummary[],
  /** Zápis otevřený mimo úpravy osoby. */
  record: null as RecordRequest | null,
});

/** Zápis otevřený mimo úpravy osoby (Prameny, Fotky a soubory, čtecí karta); okno „Zápis
 *  z pramene“ pro něj ukazuje SourcesSync. */
export interface RecordRequest {
  record: Citation;
  isNew: boolean;
  /** Osoby, jejichž údaje se nabídnou jako první. */
  people: number[];
  /** Jen k prohlížení (uzamčená osoba). */
  locked?: boolean;
}

export function openRecord(request: RecordRequest) {
  sourcesState.record = request;
}

/** Nový prázdný zápis. */
export function emptyRecord(source = 0): Citation {
  return { source, page: "", url: "", note: "", images: [], frames: [] };
}

export function emptySource(): SourceData {
  return { title: "", author: "", repository: "", call_number: "", url: "", note: "", scope: emptyScope(), document: "" };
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

/** Krátký popis rozsahu: „N, Z · 1784–1830 · Mirotice, Obory“. */
export function scopeText(s: SourceScope | undefined): string {
  if (!s) return "";
  const kinds = s.kinds.map((k) => tx().kindShort[k] ?? k).join(", ");
  const years = s.from != null || s.to != null ? `${s.from ?? "…"}–${s.to ?? "…"}` : "";
  return [kinds, years === `${s.from}–${s.from}` ? String(s.from) : years, s.places.join(", "), s.volume ? tx().volumeOf(s.volume) : ""].filter(Boolean).join(" · ");
}

/** Druh knihy podle události, ke které se zapisuje. */
const KIND_OF: Record<string, string> = { birth: "birth", baptism: "birth", marriage: "marriage", death: "death", burial: "death" };

/** Předvyplnění nové knihy u události: druh a obec podle události, archiv z naposledy použité knihy. */
export async function newBookFor(event: EventQuery | null): Promise<Pick<SourceData, "repository" | "scope">> {
  const known = await invoke<{ town: string; repository: string }>("source_defaults", { place: event?.place ?? "" }).catch(() => null);
  const kind = KIND_OF[event?.kind ?? ""];
  return {
    repository: known?.repository ?? "",
    scope: { ...emptyScope(), kinds: kind ? [kind] : [], places: known?.town ? [known.town] : [] },
  };
}

/** Rozsah knihy z popisu zápisu („Gemeinde Solca 1878, V.“): druh se vezme z události a rok je
 *  jen začátek období, kniha bývá delší. `null`, když text je název knihy („Matrika N Zhoř
 *  1843–1890“) nebo se z něj rozsah nepozná; pak zůstane názvem. */
export async function scopeOfEntry(text: string, eventKind: string | undefined): Promise<SourceScope | null> {
  const kind = KIND_OF[eventKind ?? ""];
  const g = await invoke<SourceScope>("source_guess_scope", { title: text }).catch(() => null);
  if (!kind || !g || g.kinds.length || !g.places.length || g.from == null || g.from !== g.to) return null;
  return { ...g, kinds: [kind], to: null };
}

/** Obrázky ve schránce při vložení (snímek obrazovky, zkopírovaný obrázek). */
export function clipboardImages(e: ClipboardEvent): File[] {
  return [...(e.clipboardData?.files ?? [])].filter((f) => f.type.startsWith("image/"));
}

/** Obrázek vložený u pramene; `same` = stejný už v rodokmenu byl a použil se ten. */
export interface AddedImage {
  id: number;
  same: SameMedia | null;
}

/** Vloží k prameni obrázek ze souboru. Všechny cesty vkládání jdou tudy, aby se nerozešly s jádrem. */
export async function addImageFile(path: string, title: string, shrink: boolean): Promise<AddedImage> {
  return (await invoke<Edited<AddedImage>>("source_add_image_file", { path, title, shrink })).value;
}

/** Text bez diakritiky a velkých písmen (porovnání názvů pramenů). */
export function fold(s: string): string {
  return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().trim();
}

// ───── zápisy, které už v rodokmenu jsou („Použít zápis, který už máte“) ─────

/** Zápis (citace) k převzetí, viz `citation_entries` v jádře. */
export interface CitationEntry {
  /** Citace, ke které se nový údaj připojí jako ke sdílenému zápisu. */
  citation: number;
  source: number;
  page: string;
  url: string;
  note: string;
  images: number[];
  frames: ImageFrame[];
  /** Všechny osoby, u kterých zápis je. */
  people: { id: number; name: string }[];
  /** Údaje, u kterých zápis je, od naposledy přidaného. */
  uses: { people: number[]; event_kind: string | null; date: string }[];
  event_kind: string | null;
  date: string;
  /** Vzdálenost od osoby (0 ona sama, 1 rodič, dítě, partner …); null = není blízký příbuzný. */
  distance: number | null;
}

/** Osoby zápisu, jejich příbuzní a fotky přiřazené lidem, viz `pick_context` v jádře. */
export interface PickContext {
  /** Osoby, u kterých zápis vzniká (u svazku oba partneři). */
  current: number[];
  /** `of`: čí příbuzný to je, když je osob víc; null = všech stejně. */
  near: { id: number; distance: number; name: string; of: number | null }[];
  owners: [media: number, person: number][];
}

/** Pramen, který jde vybrat (bez přihrádky zápisů bez knihy). */
export function realSource(id: number | null | undefined): SourceInfo | undefined {
  const s = id ? sourceById(id) : undefined;
  return s && !s.unsorted ? s : undefined;
}

/** Údaje pramene bez počtů a dalších údajů, které jen dopočítává jádro. */
export function sourceData(s: SourceInfo): SourceData {
  const { title, author, repository, call_number, url, note, scope, document } = $state.snapshot(s);
  return { title, author, repository, call_number, url, note, scope, document };
}

/** Okno otevřené z formuláře se přesune na konec stránky, aby bylo nad ním. */
export function toBody(node: HTMLElement) {
  document.body.appendChild(node);
  return { destroy: () => node.remove() };
}
