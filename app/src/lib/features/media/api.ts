// Fotky, dokumenty, soubory a portréty: typy, příkazy jádra a pomůcky.
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "$lib/fileDialog";
import { mediaUrl } from "$lib/labels";
import type { Edited, PersonRef, PortraitChange } from "$lib/types";
import { locale, t } from "$lib/i18n";
import { isWindows } from "$lib/keys";
import type { AppApi } from "../types";
import type { CropOrder, CropPlan } from "./cropOnly";
import { tx as placeTx } from "./placeTexts";
import { tx } from "./texts";
import { errorText, yearNumber } from "$lib/util";

export type MediaKind = "photo" | "document" | "file" | "portrait";

export interface MediaItem {
  id: number;
  kind: MediaKind | string;
  title: string;
  year: string;
  comment: string;
  file_type: string;
  linked_path: string | null;
  embedded: boolean;
  size: number | null;
  missing: boolean;
  persons: number;
  portraits: number;
  /** Kolik zápisů u pramenů ho má jako snímek. */
  citations: number;
}

/** Komu médium patří a u kterých událostí je snímkem. */
export interface MediaOwners {
  id: number;
  persons: number[];
  /** Rok nejstarší z událostí. */
  event_year: number | null;
  events: { kind: string; year: number | null; place: string }[];
}

export interface MediaDetail {
  item: MediaItem;
  persons: PersonRef[];
  portraits: PersonRef[];
}

export interface NewMedia {
  path: string;
  kind: string;
  title: string;
  year: string;
  comment: string;
  link: boolean;
  /** Uložit úsporněji (viz shrink.svelte.ts). */
  shrink?: boolean;
}

/** Médium, které už v rodokmenu je, a kde se používá. */
export interface SameMedia {
  item: MediaItem;
  persons: PersonRef[];
  portraits: PersonRef[];
  /** Názvy pramenů, u kterých je jako snímek. */
  sources: string[];
}

/** Co se o vybraném souboru ví před vložením. */
export interface FileCheck {
  same: SameMedia | null;
  /** Pořadí dřívějšího souboru ve výběru se stejným obsahem. */
  repeats: number | null;
}

export interface PathFix {
  from: string;
  to: string;
  found: number;
}

/** Název druhu média v jazyce programu. */
export function kindLabel(kind: string): string {
  return tx().kinds[kind] ?? kind;
}

export function kindPlural(kind: string): string {
  return tx().kindsPlural[kind] ?? kind;
}

/** Druh pro věty o stejném souboru: portrét je také fotka. */
export const sameKind = (m: SameMedia) => (m.item.kind === "portrait" ? "photo" : m.item.kind);

/** Kde se médium používá: „Jan Novák, Josef Novák; portrét: …; pramen: …“ (může být prázdné). */
export function sameWhere(m: SameMedia): string {
  const list = (names: string[]) =>
    names.length > 3 ? `${names.slice(0, 3).join(", ")} ${tx().sameMore(names.length - 3)}` : names.join(", ");
  const name = (p: PersonRef) => p.name || t().common.noName;
  const portraits = m.portraits.filter((p) => !m.persons.some((o) => o.id === p.id));
  return [
    list(m.persons.map(name)),
    portraits.length ? tx().samePortrait(list(portraits.map(name))) : "",
    m.sources.length ? tx().sameSource(list(m.sources)) : "",
  ]
    .filter(Boolean)
    .join("; ");
}

const IMAGE = /^(jpe?g|png|gif|bmp|webp|svg|avif)$/i;

/** Jde soubor zobrazit jako obrázek v okně? */
export function isViewable(m: Pick<MediaItem, "file_type" | "missing">): boolean {
  return !m.missing && IMAGE.test(m.file_type);
}

const AUDIO = /^(mp3|m4a|aac|wav|ogg|oga|opus|flac)$/i;
const VIDEO = /^(mp4|m4v|mov|webm|ogv)$/i;

/** Zvukový soubor, který může okno programu zkusit přehrát. */
export function isAudio(m: Pick<MediaItem, "file_type" | "missing">): boolean {
  return !m.missing && AUDIO.test(m.file_type);
}

/** Video, které může okno programu zkusit přehrát. */
export function isVideo(m: Pick<MediaItem, "file_type" | "missing">): boolean {
  return !m.missing && VIDEO.test(m.file_type);
}

export function isImagePath(path: string): boolean {
  return IMAGE.test(extension(path)) || /\.(tiff?|heic)$/i.test(path);
}

export function extension(path: string): string {
  const name = fileName(path);
  const i = name.lastIndexOf(".");
  return i > 0 ? name.slice(i + 1).toLowerCase() : "";
}

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export function stem(path: string): string {
  const name = fileName(path);
  const i = name.lastIndexOf(".");
  return i > 0 ? name.slice(0, i) : name;
}

/** Adresa obrázku s číslem verze, aby se po přepojení souboru načetl znovu. */
export function imageUrl(id: number, version = 0): string {
  const url = mediaUrl(id);
  return `${url}${url.includes("?") ? "&" : "?"}v=${version}`;
}

/** Celá fotka v plné velikosti jako PNG (jiný formát obrázků schránka nebere). */
async function fullPng(src: string): Promise<Blob> {
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.src = src;
  await img.decode();
  const c = document.createElement("canvas");
  c.width = img.naturalWidth;
  c.height = img.naturalHeight;
  c.getContext("2d")!.drawImage(img, 0, 0);
  const blob = await new Promise<Blob | null>((r) => c.toBlob(r, "image/png"));
  if (!blob) throw new Error("PNG");
  return blob;
}

/** Zkopíruje fotku (podle její adresy) do schránky. */
export function copyPhoto(url: string): Promise<void> {
  // ClipboardItem s příslibem, aby Safari (WebKit) neztratilo oprávnění, než se fotka připraví
  return navigator.clipboard.write([new ClipboardItem({ "image/png": fullPng(url) })]);
}

/** Kilobajt, jak ho počítá systém: Průzkumník ve Windows 1024 bajtů, Finder a Linux 1000. */
export const KILO = isWindows ? 1024 : 1000;

export function sizeLabel(bytes: number | null): string {
  if (bytes === null) return "";
  if (bytes < KILO) return `${bytes} B`;
  if (bytes < KILO * KILO) return `${Math.round(bytes / KILO)} kB`;
  return `${(bytes / KILO / KILO).toLocaleString(locale(), { maximumFractionDigits: 1 })} MB`;
}

/** Jednotka pro tabulku velikostí, která se má dát sečíst: velké rodokmeny v desetinách MB, malé v kB. */
export function sizeUnit(total: number): { step: number; label: (n: number) => string } {
  return total >= KILO * KILO
    ? { step: (KILO * KILO) / 10, label: (n) => `${(n / 10).toLocaleString(locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 })} MB` }
    : { step: KILO, label: (n) => `${n.toLocaleString(locale())} kB` };
}

/** Popis média do seznamu: název a rok. */
export function caption(m: Pick<MediaItem, "title" | "year">): string {
  return [m.title, m.year].filter(Boolean).join(", ") || tx().untitled;
}

/** Počet osob slovy: „1 osoba“, „3 osoby“, „5 osob“. */
export function personsLabel(n: number): string {
  return tx().persons(n);
}

export type SortOrder = "own" | "title" | "year" | "type";

export const SORT_ORDERS: SortOrder[] = ["own", "title", "year", "type"];

/** Řazení jako v Ancestry 1: abecedně, chronologicky (podle roku), podle typu souboru. */
export function sorted<T extends MediaItem>(items: T[], order: SortOrder): T[] {
  const byTitle = (a: T, b: T) => a.title.localeCompare(b.title, locale());
  const year = (m: T) => yearNumber(m.year) ?? Infinity;
  switch (order) {
    case "title":
      return [...items].sort(byTitle);
    case "year":
      return [...items].sort((a, b) => year(a) - year(b) || byTitle(a, b));
    case "type":
      return [...items].sort((a, b) => a.file_type.localeCompare(b.file_type) || byTitle(a, b));
    default:
      return items;
  }
}

// Nastavení, která si okno pamatuje (vkládat odkazem, řazení).
const PREFS_KEY = "atavia.media";
/** Velký obrázek při vkládání uložit úsporněji: zeptat se, vždy, nikdy. */
export type ShrinkMode = "ask" | "always" | "never";
interface Prefs {
  link: boolean;
  sort: SortOrder;
  /** Dřív se jmenovalo `shrink` a „vždy“ platilo jen pro PNG, BMP a TIFF; na fotky se program zeptá znovu. */
  large: ShrinkMode;
}
const DEFAULTS: Prefs = { link: false, sort: "own", large: "ask" };
export function prefs(): Prefs {
  try {
    const { shrink, ...saved } = JSON.parse(localStorage.getItem(PREFS_KEY) ?? "{}");
    return { ...DEFAULTS, ...(shrink === "never" && { large: shrink }), ...saved };
  } catch {
    return { ...DEFAULTS };
  }
}
export function savePrefs(p: Partial<Prefs>) {
  localStorage.setItem(PREFS_KEY, JSON.stringify({ ...prefs(), ...p }));
}

// Testy ovládání nemohou klikat v systémových dialozích; podstrčí cesty přes window.
type TestHooks = { __mediaPick?: string[]; __mediaSave?: string; __mediaFolder?: string };
const hooks = () => globalThis as unknown as TestHooks;

export async function pickFiles(images = false, multiple = true): Promise<string[]> {
  const preset = hooks().__mediaPick;
  if (preset) {
    hooks().__mediaPick = undefined;
    return preset;
  }
  const result = await open({
    multiple,
    filters: images
      ? [{ name: tx().imagesFilter, extensions: ["jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "heic", "avif"] }]
      : undefined,
  });
  if (!result) return [];
  return Array.isArray(result) ? result : [result];
}

export async function pickSavePath(name: string, ext: string): Promise<string | null> {
  const preset = hooks().__mediaSave;
  if (preset) {
    hooks().__mediaSave = undefined;
    return preset;
  }
  return save({
    defaultPath: ext ? `${name}.${ext}` : name,
    filters: ext ? [{ name: ext.toUpperCase(), extensions: [ext] }] : undefined,
  });
}

export async function pickFolder(title: string, start?: string): Promise<string | null> {
  const preset = hooks().__mediaFolder;
  if (preset) {
    hooks().__mediaFolder = undefined;
    return preset;
  }
  const path = await open({ directory: true, title, defaultPath: start || undefined });
  return typeof path === "string" ? path : null;
}

/** Nechá uživatele ukázat přesunutou složku a opraví cesty k chybějícím souborům. Vrátí, zda se něco našlo. */
export async function locateMissing(app: AppApi): Promise<boolean> {
  try {
    const dir = await pickFolder(placeTx().findTitle);
    if (!dir) return false;
    const edited = await invoke<Edited<number>>("media_locate", { dir });
    if (edited.value) app.applyEdited(edited as Edited<unknown>);
    app.notify(edited.value ? placeTx().found(edited.value) : placeTx().notFound);
    return edited.value > 0;
  } catch (e) {
    app.error(errorText(e));
    return false;
  }
}

export { errorText };

/** Kde leží soubory rodokmenu. */
export interface MediaPlaces {
  total: number;
  free: number;
  encrypted: boolean;
  /** Společná složka odkazovaných souborů, které na disku jsou, a těch, které chybí. */
  folder: string | null;
  missing_folder: string | null;
  /** Před přesunem se uloží záloha. */
  backup: boolean;
}

export type FolderCounts = Record<"sources" | "people" | "shared" | "other", number>;

/** Navržená složka a kolik souborů přijde kam (s portréty v rodokmenu a bez nich). */
export interface OutPlan {
  dir: string;
  keep: FolderCounts;
  all: FolderCounts;
}

export interface FolderCheck {
  state: "empty" | "ours" | "used";
  subfolder: string;
}

/** Obrázek, který by mohlo jít zmenšit. */
/** Výřez u pramene ze schránky, jiný obrázek u pramene, obrázek mimo prameny, velké JPG u pramenů a mimo ně. */
export type ShrinkGroup = "clipping" | "source" | "other" | "source_jpeg" | "other_jpeg";

export interface ShrinkItem {
  id: number;
  size: number;
  group: ShrinkGroup;
}

export interface ShrinkPlan {
  items: ShrinkItem[];
  /** Kolik fotek a souborů je v rodokmenu uložených a kolik zaberou bajtů (včetně `items`). */
  stored: number;
  stored_size: number;
  /** Velikost rodokmenu a prázdné místo v něm (bajty). */
  total: number;
  free: number;
  /** Před zmenšením se uloží záloha. */
  backup: boolean;
}

export interface Shrunk {
  count: number;
  before: number;
  after: number;
  compact_error: string | null;
}

/** Úspora převodem souboru z disku na JPG. */
export interface FileSaving {
  before: number;
  after: number;
}

export const api = {
  ofPerson: (person: number) => invoke<MediaItem[]>("media_of_person", { person }),
  all: () => invoke<MediaItem[]>("media_all"),
  /** Kdo je na kterém médiu a rok události, u které je snímkem. */
  persons: () => invoke<MediaOwners[]>("media_persons"),
  detail: (id: number) => invoke<MediaDetail>("media_detail", { id }),
  add: (person: number | null, files: NewMedia[]) => invoke<Edited<number[]>>("media_add", { person, files }),
  /** Které z vybraných souborů už v rodokmenu jsou (podle obsahu, ne podle názvu). */
  check: (paths: string[], link: boolean, person: number | null) =>
    invoke<FileCheck[]>("media_check", { paths, link, person }),
  update: (id: number, data: { kind: string; title: string; year: string; comment: string }) =>
    invoke<Edited<null>>("media_update", { id, data }),
  assign: (media: number[], persons: number[]) => invoke<Edited<null>>("media_assign", { media, persons }),
  unassign: (media: number, person: number) => invoke<Edited<null>>("media_unassign", { media, person }),
  /** Portrét osoby přímo z karty (změna jde vrátit Zpět). */
  setPortrait: (person: number, change: PortraitChange) => invoke<Edited<null>>("media_set_portrait", { person, change }),
  remove: (ids: number[]) => invoke<Edited<null>>("media_delete", { ids }),
  reorder: (person: number, order: number[]) => invoke<Edited<null>>("media_reorder", { person, order }),
  relink: (id: number, path: string) => invoke<Edited<PathFix | null>>("media_relink", { id, path }),
  replacePaths: (from: string, to: string) => invoke<Edited<number>>("media_replace_paths", { from, to }),
  embed: (ids: number[]) => invoke<Edited<number>>("media_embed", { ids }),
  shrinkPlan: () => invoke<ShrinkPlan>("media_shrink_plan"),
  /** Velikosti po převodu; null = převod by nepomohl. */
  shrinkMeasure: (ids: number[]) => invoke<(number | null)[]>("media_shrink_measure", { ids }),
  shrink: (ids: number[]) => invoke<Edited<Shrunk>>("media_shrink", { ids }),
  cropPlan: () => invoke<CropPlan>("media_crop_plan"),
  /** Odloží zálohu, nechá u zápisů jen výřezy a zmenší soubor rodokmenu. */
  keepCrops: (orders: CropOrder[]) => invoke<Edited<Shrunk>>("media_keep_crops", { orders }),
  places: () => invoke<MediaPlaces>("media_places"),
  outPlan: () => invoke<OutPlan>("media_out_plan"),
  folderCheck: (dir: string) => invoke<FolderCheck>("media_folder_check", { dir }),
  moveOut: (dir: string, keepPortraits: boolean) => invoke<Edited<Shrunk>>("media_move_out", { dir, keepPortraits }),
  moveIn: () => invoke<Edited<Shrunk>>("media_move_in"),
  /** Úspora u vybraných souborů (`photos` = které jsou rodinné fotky); null = není proč se ptát. */
  fileSavings: (paths: string[], photos: string[]) => invoke<(FileSaving | null)[]>("file_savings", { paths, photos }),
  save: (id: number, path: string) => invoke<null>("media_save", { id, path }),
  open: (id: number) => invoke<null>("media_open", { id }),
  preview: (path: string) => invoke<ArrayBuffer>("file_preview", { path }),
};
