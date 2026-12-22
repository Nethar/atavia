// Typy a pomůcky bloku výročí, statistiky, seznamu osob a kalkulačky dat
// (odpovídají modulu atavia_core::calendar).
import { invoke } from "@tauri-apps/api/core";
import { t } from "$lib/i18n";
import { tx } from "./texts";
import { save } from "@tauri-apps/plugin-dialog";
import type { AppApi } from "../types";
import { errorText } from "$lib/util";

export interface Ymd {
  year: number;
  month: number;
  day: number;
}

export type AnniversaryKind = "birth" | "death" | "wedding";

export interface Anniversary {
  kind: AnniversaryKind;
  month: number;
  day: number | null;
  year: number;
  years: number;
  persons: { id: number; name: string }[];
  living: boolean;
  divorced: boolean;
  approximate: boolean;
  round: boolean;
  date: string;
  label: string;
  days_until: number | null;
  on: Ymd | null;
}

export interface AnniversaryFilter {
  births_living: boolean;
  births_deceased: boolean;
  deaths: boolean;
  weddings_living: boolean;
  weddings_deceased: boolean;
  divorced: boolean;
  approximate: boolean;
}

export const FILTER_KEYS: (keyof AnniversaryFilter)[] = [
  "births_living", "births_deceased", "deaths", "weddings_living", "weddings_deceased", "divorced", "approximate",
];

/** Názvy měsíců a dnů v týdnu v jazyce programu. */
export const months = (): string[] => t().dates.months;
export const weekdays = (): string[] => t().dates.weekdays;

/** Lidové názvy výročí svatby (jako v Ancestry 1), seřazené podle počtu let. */
export const weddingNames = (): [number, string][] =>
  Object.entries(tx().weddingNames)
    .map(([y, n]) => [Number(y), n] as [number, string])
    .sort((a, b) => a[0] - b[0]);

/** Dnešní datum podle místního času počítače. */
export function today(): Ymd {
  const d = new Date();
  return { year: d.getFullYear(), month: d.getMonth() + 1, day: d.getDate() };
}

export function toIso(d: Ymd): string {
  return `${String(d.year).padStart(4, "0")}-${String(d.month).padStart(2, "0")}-${String(d.day).padStart(2, "0")}`;
}

export function fromIso(s: string): Ymd | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  return m ? { year: +m[1], month: +m[2], day: +m[3] } : null;
}

export function weekday(d: Ymd): string {
  const js = new Date(d.year, d.month - 1, d.day);
  js.setFullYear(d.year);
  return weekdays()[(js.getDay() + 6) % 7];
}

/** „17. prosince“ */
export function dayMonth(month: number, day: number | null): string {
  return day ? t().dates.dayMonth(day, month) : months()[month - 1];
}

/** „dnes“, „zítra“, „za 3 dny“ */
export function whenText(days: number | null): string {
  if (days === null) return "";
  if (days === 0) return t().dates.today;
  if (days === 1) return t().dates.tomorrow;
  return t().dates.inDays(days);
}

// ── Nastavení bloku (pamatuje si aplikace, ne rodokmen) ──

export interface CalendarSettings {
  /** Připomínat výročí po otevření rodokmenu. */
  remind: boolean;
  /** Kolik dní dopředu připomínat. */
  remindDays: number;
  /** Která výročí připomínat. */
  remindFilter: AnniversaryFilter;
  /** Výběr výročí v okně Výročí. */
  filter: AnniversaryFilter;
  /** Výběr výročí pro kalendář (PDF, .ics). */
  calendarFilter: AnniversaryFilter;
}

export const ALL: AnniversaryFilter = {
  births_living: true,
  births_deceased: true,
  deaths: true,
  weddings_living: true,
  weddings_deceased: true,
  divorced: false,
  approximate: true,
};

const DEFAULTS: CalendarSettings = {
  remind: true,
  remindDays: 7,
  // připomínají se hlavně žijící (jako narozeniny a svatby v kalendáři Ancestry 1)
  remindFilter: { ...ALL, births_deceased: false, weddings_deceased: false, deaths: false },
  filter: { ...ALL },
  calendarFilter: { ...ALL, births_deceased: false, deaths: false, weddings_deceased: false },
};

const KEY = "calendarSettings";

export function loadSettings(): CalendarSettings {
  try {
    const s = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return {
      ...DEFAULTS,
      ...s,
      remindFilter: { ...DEFAULTS.remindFilter, ...s.remindFilter },
      filter: { ...DEFAULTS.filter, ...s.filter },
      calendarFilter: { ...DEFAULTS.calendarFilter, ...s.calendarFilter },
    };
  } catch {
    return structuredClone(DEFAULTS);
  }
}

export function saveSettings(s: CalendarSettings) {
  localStorage.setItem(KEY, JSON.stringify(s));
}

// ── Dokumenty do PDF (atavia_core::calendar::doc) ──

export interface Column {
  title: string;
  width?: number;
  right?: boolean;
}

export type Block =
  | { type: "heading"; text: string }
  | { type: "text"; text: string }
  | { type: "note"; text: string }
  | { type: "gap" }
  | { type: "table"; columns: Column[]; rows: string[][] }
  | { type: "bars"; bars: { label: string; value: number; text: string }[]; max?: number }
  | { type: "page_break" };

export interface PdfDocument {
  title: string;
  subtitle?: string;
  landscape?: boolean;
  blocks: Block[];
}

function safeName(s: string): string {
  return s.replace(/[\\/:*?"<>|]+/g, " ").trim() || "Atavia";
}

/** Uloží dokument jako PDF (zeptá se na soubor). */
export async function savePdf(app: AppApi, doc: PdfDocument, name = doc.title) {
  const path = await save({
    defaultPath: `${safeName(name)}.pdf`,
    filters: [{ name: "PDF", extensions: ["pdf"] }],
  });
  if (!path) return;
  try {
    await invoke("calendar_save_pdf", { doc, path });
    app.notify(tx().pdfSaved);
  } catch (e) {
    app.error(errorText(e));
  }
}

/** Otevře dokument jako PDF k tisku. */
export async function printPdf(app: AppApi, doc: PdfDocument) {
  try {
    await invoke("calendar_print_pdf", { doc });
  } catch (e) {
    app.error(errorText(e));
  }
}

/** Uloží prostý text (např. tabulku pro Excel). */
export async function saveText(app: AppApi, text: string, name: string, ext = "txt") {
  const path = await save({
    defaultPath: `${safeName(name)}.${ext}`,
    filters: [{ name: ext === "tsv" ? tx().tableFilter : tx().textFilter, extensions: [ext] }],
  });
  if (!path) return;
  try {
    await invoke("save_text", { path, text });
    app.notify(tx().saved);
  } catch (e) {
    app.error(errorText(e));
  }
}

export { errorText };
