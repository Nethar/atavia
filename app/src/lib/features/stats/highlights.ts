// Kalendář roku, žebříčky a krajní místa (atavia_core::calendar::highlights).
import { locale } from "$lib/i18n";
import { months, type Block } from "../anniversaries/calendar";
import type { Record as FamilyRecord, StatPerson } from "./stats";
import { tx } from "./texts";

export interface DayEntry {
  persons: StatPerson[];
  year: number;
}
export interface CalendarDay {
  month: number;
  day: number;
  count: number;
  /** Sytost barvy políčka 1–4. */
  level: number;
  /** Nejvýš 50 záznamů od nejstaršího; počet je v `count`. */
  entries: DayEntry[];
}
export interface YearCalendar {
  days: CalendarDay[];
  months: number[];
  month_days: number[];
  total: number;
}
export interface Ranked {
  name: string;
  count: number;
}
export type Side = "north" | "south" | "east" | "west";
export interface ExtremePlace {
  side: Side;
  place: string;
  area: string[];
  lat: number;
  lon: number;
  count: number;
  persons: StatPerson[];
}
/** Zemřelé dítě (atavia_core::calendar::child_mortality). */
export interface ChildDeath {
  person: StatPerson;
  born: number;
  died: number;
  /** „3 měsíce a 5 dní“ */
  age: string;
}
export interface ChildMortality {
  /** Osoby s přesným datem narození i úmrtí (základ procent). */
  total: number;
  infants: ChildDeath[];
  children: ChildDeath[];
}
/** Rekordy v rodině (atavia_core::calendar::family_records); popisky jsou už v jazyce programu. */
export interface RecordGroup {
  title: string;
  /** Čí věk se počítá: „věk při narození dítěte“. */
  note: string;
  records: FamilyRecord[];
}
export type CalendarKind = "births" | "weddings" | "deaths";
export interface Highlights extends Record<CalendarKind, YearCalendar> {
  male_names: Ranked[];
  female_names: Ranked[];
  occupations: Ranked[];
  large_families: { partners: StatPerson[]; children: number }[];
  extremes: ExtremePlace[];
  child_mortality: ChildMortality;
  family_records: RecordGroup[];
}

export const CALENDARS: CalendarKind[] = ["births", "weddings", "deaths"];
export const DAYS = Array.from({ length: 31 }, (_, i) => i + 1);

/** Dny v měsíci (1–12) v přestupném roce. */
export function daysInMonth(month: number): number {
  return new Date(2000, month, 0).getDate();
}

/** „Vyplněno 203 dní z 366 (55,5 %).“ */
export function filledText(c: YearCalendar): string {
  const n = c.days.length;
  return tx().daysFilled(n, ((n * 100) / 366).toLocaleString(locale(), { maximumFractionDigits: 1 }));
}

/** Záznam dne: „Jan Novák, Marie Dvořáková (1850)“. */
export function entryText(e: DayEntry): string {
  return `${e.persons.map((p) => p.name).join(", ")} (${e.year})`;
}

/** Žebříčky s nadpisy, jen neprázdné. */
export function rankings(h: Highlights): { title: string; rows: Ranked[] }[] {
  const x = tx();
  return [
    { title: x.maleNames, rows: h.male_names },
    { title: x.femaleNames, rows: h.female_names },
    { title: x.occupations, rows: h.occupations },
  ].filter((r) => r.rows.length);
}

/** Svatby a rodiče jako část dokumentu do PDF a textu. */
export function familyRecordBlocks(h: Highlights): Block[] {
  if (!h.family_records.length) return [];
  return [
    { type: "heading", text: tx().familyRecords },
    ...h.family_records.map(
      (g): Block => ({
        type: "table",
        columns: [
          { title: g.title, width: 2.2 },
          { title: "", width: 2 },
          { title: g.note, width: 2.4 },
        ],
        rows: g.records.map((r) => [r.label, r.persons.map((p) => p.name).join(", "), r.value]),
      }),
    ),
  ];
}

/** Žebříčky a krajní místa jako část dokumentu do PDF a textu. */
export function highlightBlocks(h: Highlights): Block[] {
  const x = tx();
  const blocks: Block[] = [];
  const table = (title: string, rows: string[][]) => {
    blocks.push({ type: "heading", text: title });
    blocks.push({ type: "table", columns: [{ title: "", width: 4 }, { title: x.count, width: 1, right: true }], rows });
  };
  for (const r of rankings(h)) table(r.title, r.rows.map((n) => [n.name, `${n.count}`]));
  if (h.large_families.length) {
    table(x.largeFamilies, h.large_families.map((f) => [f.partners.map((p) => p.name).join(", "), `${f.children}`]));
  }
  if (h.extremes.length) {
    blocks.push({ type: "heading", text: x.extremes });
    blocks.push({
      type: "table",
      columns: [{ title: "", width: 1.4 }, { title: "", width: 3 }, { title: "", width: 3 }],
      rows: h.extremes.map((e) => {
        const names = e.persons.map((p) => p.name).join(", ");
        const more = e.count - e.persons.length;
        return [x.sides[e.side], [e.place, ...e.area].join(", "), more ? `${names} ${x.more(more)}` : names];
      }),
    });
  }
  return blocks;
}

/** Tři kalendáře roku jako tabulky (na šířku, každý na své stránce). */
export function calendarBlocks(h: Highlights): Block[] {
  const blocks: Block[] = [];
  for (const kind of CALENDARS) {
    const c = h[kind];
    if (!c.total) continue;
    if (blocks.length) blocks.push({ type: "page_break" });
    const counts = new Map(c.days.map((d) => [`${d.month}-${d.day}`, d.count]));
    const cell = (m: number, d: number) => (d > daysInMonth(m) ? "×" : `${counts.get(`${m}-${d}`) ?? ""}`);
    blocks.push({ type: "heading", text: tx()[kind] });
    blocks.push({
      type: "table",
      columns: [
        { title: "", width: 2.6 },
        ...DAYS.map((d) => ({ title: `${d}`, width: 1, right: true })),
        { title: "Σ", width: 1.6, right: true },
      ],
      rows: [
        ...months().map((name, i) => [name, ...DAYS.map((d) => cell(i + 1, d)), `${c.months[i]}`]),
        ["Σ", ...c.month_days.map(String), `${c.total}`],
      ],
    });
    blocks.push({ type: "text", text: filledText(c) });
  }
  blocks.push({ type: "note", text: tx().yearNote });
  return blocks;
}
