// Typy statistiky rodokmenu a četností jmen (atavia_core::calendar::stats, names).
import { locale } from "$lib/i18n";
import { months, weekdays, type Block } from "../anniversaries/calendar";
import { highlightBlocks, type Highlights } from "./highlights";
import { tx } from "./texts";

export interface StatPerson {
  id: number;
  name: string;
}
export interface PersonAge {
  person: StatPerson;
  age: string;
  years: number;
}
export interface GroupStats {
  label: string;
  count: number;
  living: number;
  oldest_deceased: PersonAge | null;
  youngest_deceased: PersonAge | null;
  oldest_living: PersonAge | null;
  youngest_living: PersonAge | null;
  avg_lifespan: number | null;
  lifespan_count: number;
  avg_first_marriage: number | null;
  first_marriage_count: number;
  avg_first_child: number | null;
  first_child_count: number;
  common_names: string[];
  common_name_count: number;
}
export interface Record {
  label: string;
  value: string;
  persons: StatPerson[];
}
export interface TreeStatistics {
  people: number;
  living: number;
  men: number;
  men_living: number;
  women: number;
  women_living: number;
  unknown_sex: number;
  families: number;
  marriages: number;
  divorces: number;
  generations: number;
  places: number;
  earliest_birth: PersonAge | null;
  latest_birth: PersonAge | null;
  groups: GroupStats[];
  records: Record[];
  months: [number, number, number][];
  weekdays: [number, number, number][];
  centuries: { label: string; births: number; avg_lifespan: number | null }[];
  trivia: string[];
  ignored_old_living: number;
  highlights: Highlights;
}

export type NameField = "given" | "surname" | "birth_surname";
export type SexFilter = "all" | "male" | "female";
export interface NameCount {
  name: string;
  count: number;
  men: number;
  women: number;
  percent: number;
}
export interface NameFrequencies {
  rows: NameCount[];
  total: number;
  distinct: number;
}

export const NAME_FIELDS: NameField[] = ["given", "surname", "birth_surname"];
export const SEXES: SexFilter[] = ["all", "male", "female"];

/** „64 let“ (zaokrouhleno), nebo pomlčka. */
export function years(y: number | null): string {
  if (y === null) return "–";
  const n = Math.round(y);
  return tx().years(n);
}

export function ageText(a: PersonAge | null): string {
  return a ? `${a.person.name} (${a.age})` : "–";
}

export function percent(p: number): string {
  return `${p.toLocaleString(locale(), { maximumFractionDigits: 1 })} %`;
}

const COLS = () => [tx().births, tx().deaths, tx().weddings];

/** Statistika jako dokument do PDF (i jako prostý text). */
export function statsBlocks(s: TreeStatistics): Block[] {
  const blocks: Block[] = [];
  const x = tx();
  blocks.push({ type: "heading", text: x.counts });
  blocks.push({
    type: "table",
    columns: [{ title: "", width: 3 }, { title: x.total, width: 1, right: true }, { title: x.living, width: 1, right: true }],
    rows: [
      [x.people, `${s.people}`, `${s.living}`],
      [x.men, `${s.men}`, `${s.men_living}`],
      [x.women, `${s.women}`, `${s.women_living}`],
      ...(s.unknown_sex ? [[x.unknownSex, `${s.unknown_sex}`, ""]] : []),
      [x.families, `${s.families}`, ""],
      [x.marriages, `${s.marriages}`, ""],
      [x.divorces, `${s.divorces}`, ""],
      [x.generations, `${s.generations}`, ""],
      [x.places, `${s.places}`, ""],
    ],
  });
  blocks.push({ type: "heading", text: x.age });
  const g = s.groups;
  const row = (label: string, f: (x: GroupStats) => string) => [label, ...g.map(f)];
  blocks.push({
    type: "table",
    columns: [{ title: "", width: 2 }, ...g.map((y) => ({ title: y.label, width: 2 }))],
    rows: [
      row(x.oldestDeceased, (y) => ageText(y.oldest_deceased)),
      row(x.youngestDeceased, (y) => ageText(y.youngest_deceased)),
      row(x.oldestLiving, (y) => ageText(y.oldest_living)),
      row(x.youngestLiving, (y) => ageText(y.youngest_living)),
      row(x.avgLifespan, (y) => years(y.avg_lifespan)),
      row(x.avgFirstMarriage, (y) => years(y.avg_first_marriage)),
      row(x.avgFirstChild, (y) => years(y.avg_first_child)),
      row(x.commonName, (y) => (y.common_names.length ? `${y.common_names.join(", ")} (${y.common_name_count}×)` : "–")),
    ],
  });
  if (s.records.length) {
    blocks.push({ type: "heading", text: x.records });
    blocks.push({
      type: "table",
      columns: [{ title: "", width: 2 }, { title: "", width: 2 }, { title: "", width: 3 }],
      rows: s.records.map((r) => [r.label, r.value, r.persons.map((p) => p.name).join("; ")]),
    });
  }
  if (s.trivia.length) {
    blocks.push({ type: "heading", text: x.trivia });
    for (const line of s.trivia) blocks.push({ type: "text", text: line });
  }
  blocks.push(...highlightBlocks(s.highlights));
  blocks.push({ type: "heading", text: x.months });
  blocks.push({
    type: "table",
    columns: [{ title: x.month, width: 2 }, ...COLS().map((c) => ({ title: c, width: 1, right: true }))],
    rows: s.months.map((r, i) => [months()[i], ...r.map(String)]),
  });
  blocks.push({ type: "heading", text: x.weekdays });
  blocks.push({
    type: "table",
    columns: [{ title: x.day, width: 2 }, ...COLS().map((c) => ({ title: c, width: 1, right: true }))],
    rows: s.weekdays.map((r, i) => [weekdays()[i], ...r.map(String)]),
  });
  if (s.centuries.length) {
    blocks.push({ type: "heading", text: x.centuries });
    blocks.push({
      type: "table",
      columns: [{ title: x.century, width: 2 }, { title: x.born, width: 1, right: true }, { title: x.avgLifespan, width: 1.5, right: true }],
      rows: s.centuries.map((c) => [c.label, `${c.births}`, years(c.avg_lifespan)]),
    });
  }
  blocks.push({
    type: "note",
    text: x.note,
  });
  return blocks;
}

/** Dokument jako prostý text (pro „Uložit jako text“). */
export function blocksToText(title: string, blocks: Block[]): string {
  const out = [title, ""];
  for (const b of blocks) {
    if (b.type === "heading") out.push("", b.text.toUpperCase());
    else if (b.type === "text" || b.type === "note") out.push(b.text);
    else if (b.type === "table") {
      const widths = b.columns.map((c, i) => Math.max(c.title.length, ...b.rows.map((r) => (r[i] ?? "").length)));
      const line = (cells: string[]) =>
        cells.map((c, i) => (b.columns[i]?.right ? c.padStart(widths[i]) : c.padEnd(widths[i]))).join("  ").trimEnd();
      if (b.columns.some((c) => c.title)) out.push(line(b.columns.map((c) => c.title)));
      for (const r of b.rows) out.push(line(r));
    } else if (b.type === "bars") {
      for (const bar of b.bars) out.push(`${bar.label}\t${bar.text}`);
    }
  }
  return out.join("\n") + "\n";
}
