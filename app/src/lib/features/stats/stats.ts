// Typy statistiky rodokmenu a četností jmen (atavia_core::calendar::stats, names).
import { locale } from "$lib/i18n";
import { tx as gapsTx } from "../gaps/texts";
import type { GenerationStat } from "../gaps/types";
import { months, weekdays, type Block } from "../anniversaries/calendar";
import { familyRecordBlocks, highlightBlocks, type ChildDeath, type ChildMortality, type Highlights } from "./highlights";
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
/** Sloupec grafu narození (atavia_core::calendar::births). */
export interface BirthPeriod {
  /** „1850“, „19. století“, u vynechané mezery „…“ */
  label: string;
  /** „1850–1859“ */
  title: string;
  count: number;
  gap: boolean;
}
export type BirthsBy = "decades" | "centuries";
export interface Births extends globalThis.Record<BirthsBy, BirthPeriod[]> {
  total: number;
}
/** Zaplněnost vývodu (atavia_core::calendar::pedigree). */
export interface PedigreeFill {
  generations: GenerationStat[];
  known: number;
  expected: number;
  /** Kolik míst obsadil předek, který už ve vývodu je. */
  repeated: number;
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
  births: Births;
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

/** Bublina sloupce: „1850–1859: 12“. */
export const bornIn = (p: BirthPeriod): string => `${p.title}: ${p.count}`;

export const share = (known: number, expected: number): number => (expected ? (known * 100) / expected : 0);

/** Podíl známých míst; nepatrný se nezaokrouhlí na nulu. */
export function fillPercent(known: number, expected: number): string {
  const p = share(known, expected);
  return p > 0 && p < 0.1 ? `< ${percent(0.1)}` : percent(p);
}

/** Zaplněnost vývodu jako dokument do PDF i textu. */
export function fillBlocks(f: PedigreeFill): Block[] {
  const x = tx();
  const n = (v: number) => v.toLocaleString(locale());
  if (!f.generations.length) return [{ type: "text", text: x.fillNone }];
  return [
    {
      type: "bars",
      // pruh ukazuje podíl z celé generace, proto má graf pevné maximum 100 %
      max: 100,
      bars: f.generations.map((g) => ({
        label: `${gapsTx().generation(g.generation)}: ${x.fillKnown(n(g.known), n(g.expected))}`,
        value: share(g.known, g.expected),
        text: fillPercent(g.known, g.expected),
      })),
    },
    { type: "text", text: x.fillTotal(f.generations.length, n(f.known), n(f.expected), fillPercent(f.known, f.expected)) },
    ...(f.repeated ? [{ type: "text", text: x.fillRepeated(f.repeated) } as Block] : []),
    { type: "note", text: x.fillNote },
  ];
}

/** Řádky dětské úmrtnosti: popisek, „12 (8,5 %)“ a zemřelé děti. */
export function mortalityRows(m: ChildMortality): { label: string; value: string; dead: ChildDeath[] }[] {
  const x = tx();
  return [
    { label: x.diedInfant, dead: m.infants },
    { label: x.diedChild, dead: m.children },
  ].map((r) => ({ ...r, value: `${r.dead.length} (${fillPercent(r.dead.length, m.total)})` }));
}

/** „1850–1851, 3 měsíce a 5 dní“ */
export const childDeathText = (c: ChildDeath): string => `${c.born === c.died ? c.born : `${c.born}–${c.died}`}, ${c.age}`;

function mortalityBlocks(m: ChildMortality): Block[] {
  if (!m.total) return [];
  const rows = mortalityRows(m);
  const blocks: Block[] = [
    { type: "heading", text: tx().childMortality },
    {
      type: "table",
      columns: [{ title: "", width: 2 }, { title: "", width: 1, right: true }],
      rows: rows.map((r) => [r.label, r.value]),
    },
    { type: "note", text: tx().childMortalityNote(m.total) },
  ];
  for (const r of rows.filter((r) => r.dead.length)) {
    blocks.push({
      type: "table",
      columns: [{ title: r.label, width: 1 }, { title: "", width: 1 }],
      rows: r.dead.map((c) => [c.person.name, childDeathText(c)]),
    });
  }
  return blocks;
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
  blocks.push(...familyRecordBlocks(s.highlights));
  blocks.push(...mortalityBlocks(s.highlights.child_mortality));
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
  if (s.births.total) {
    blocks.push({ type: "heading", text: `${x.births} – ${x.byDecade.toLocaleLowerCase(locale())}` });
    blocks.push({
      type: "bars",
      bars: s.births.decades.map((p) => ({ label: p.gap ? p.label : p.title, value: p.count, text: p.gap ? "" : `${p.count}` })),
    });
  }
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
