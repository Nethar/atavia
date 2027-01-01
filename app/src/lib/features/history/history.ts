// Historie změn: záznamy z jádra (příkaz `history_list`, viz changelog.rs), dny a hledání.
import { fold } from "../../peopleList.ts";

/** Jeden změněný údaj. Chybí-li `old`, přibyl; chybí-li `new`, zmizel. */
export interface ChangeItem {
  who: string;
  person?: number;
  what: string;
  kind?: string;
  field?: string;
  label?: string;
  old?: string;
  new?: string;
}

export interface ChangeDetail {
  items: ChangeItem[];
  more?: number;
  /** Velká úprava: místo výpisu je jen souhrn `people` (ten může chybět). */
  large?: boolean;
  people?: PeopleCount;
}

export interface PeopleCount {
  added: number;
  changed: number;
  removed: number;
}

export interface Entry {
  id: number | null;
  label: string;
  at: string;
  person: number | null;
  /** Chybí u úprav ze starší verze programu. */
  detail?: ChangeDetail | null;
  /** Jen u dřívějších změn: kdy byla úprava vrácena zpět. */
  undone?: string | null;
}

export interface HistoryList {
  done: Entry[];
  undone: Entry[];
  earlier?: Entry[];
}

/** Řádek okna. `steps` = o kolik kroků se posunout do stavu po úpravě; `null` = už jen k prohlížení. */
export interface Row {
  key: string;
  entry: Entry | null;
  /** Začátek práce: stav při otevření (bez úpravy). */
  start?: boolean;
  steps: number | null;
  state: "done" | "undone" | "earlier";
}

export const toDate = (at: string) => new Date(at.endsWith("Z") ? at : at + "Z");

/** Řádky od nejnovější úpravy: vrácené, provedené, stav při otevření, dřívější. */
export function rowsOf(h: HistoryList): Row[] {
  const n = h.done.length;
  return [
    ...h.undone.map((entry, i): Row => ({ key: `u${entry.id ?? i}`, entry, steps: i + 1, state: "undone" })).reverse(),
    ...h.done.map((entry, i): Row => ({ key: `d${entry.id ?? i}`, entry, steps: i + 1 - n, state: "done" })).reverse(),
    { key: "start", entry: null, start: true, steps: -n, state: "done" },
    ...(h.earlier ?? []).map((entry, i): Row => ({ key: `e${entry.id ?? i}`, entry, steps: null, state: "earlier" })),
  ];
}

const dayKey = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;

/** Nadpis dne: „Dnes“, „Včera“, jinak den v týdnu a datum. */
export function dayTitle(d: Date, locale: string, now = new Date()): string {
  const noon = (x: Date) => Date.UTC(x.getFullYear(), x.getMonth(), x.getDate());
  const days = Math.round((noon(d) - noon(now)) / 86_400_000);
  const text =
    days === 0 || days === -1
      ? new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(days, "day")
      : d.toLocaleDateString(locale, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** Seskupí řádky po dnech; stav při otevření patří ke dni úpravy nad ním (nebo pod ním). */
export function byDays(rows: Row[], locale: string, now = new Date()): { key: string; title: string; rows: Row[] }[] {
  const out: { key: string; title: string; rows: Row[] }[] = [];
  let waiting: Row[] = [];
  for (const row of rows) {
    const date = row.entry ? toDate(row.entry.at) : null;
    const last = out[out.length - 1];
    if (!date || isNaN(date.getTime())) {
      if (last) last.rows.push(row);
      else waiting.push(row);
      continue;
    }
    const key = dayKey(date);
    if (last?.key === key) last.rows.push(row);
    else {
      out.push({ key, title: dayTitle(date, locale, now), rows: [...waiting, row] });
      waiting = [];
    }
  }
  return waiting.length ? [...out, { key: "", title: "", rows: waiting }] : out;
}

/** Text úpravy pro hledání: popis, osoby a hodnoty; `now` je dnešní jméno osoby (mohlo se změnit). */
export function searchText(e: Entry, now = ""): string {
  const items = e.detail?.items ?? [];
  return fold([e.label, now, ...items.flatMap((i) => [i.who, i.label ?? "", i.old ?? "", i.new ?? ""])].join(" "));
}
