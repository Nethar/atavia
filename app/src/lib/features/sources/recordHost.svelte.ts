// Okno „Zápis z pramene“ nad rozepsaným formulářem osoby nebo svazku. Formulář (PersonEditor,
// FamilyEditor) založí hostitele, řádky zápisů u údajů přes něj okno otevřou a uložený
// zápis se promítne do rozepsaných údajů.
import { getContext, setContext } from "svelte";
import { emptyEvent } from "$lib/edit";
import type { Citation, EventData } from "$lib/types";
import { HERE, type OwnFact } from "./facts";
import { applyRecord, recordKey } from "./recordDraft";
import { emptyRecord } from "./state.svelte";
import type { RecordResult } from "./RecordDialog.svelte";

export interface RecordOwner {
  person(): number | null;
  family(): number | null;
  /** Jméno osoby z formuláře. */
  name(): string;
  events(): EventData[];
  /** Zápisy u osoby obecně; `undefined` = formulář je neupravuje (svazek). */
  general?(): Citation[];
  setGeneral?(list: Citation[]): void;
}

/** Údaj, u kterého se okno otevřelo. Karta se mezitím může uložit a načíst znovu (nová
 *  událost dostane číslo), proto se hledá podle obsahu, ne podle pořadí. */
interface Place {
  general: boolean;
  id: number | null;
  kind: string;
  date: string;
  place: string;
  at: number;
}

interface Request {
  place: Place;
  /** Pořadí zápisu u údaje; null = nový. */
  index: number | null;
  record: Citation;
  files: File[];
  paths: string[];
}

export class RecordHost {
  request = $state<Request | null>(null);
  constructor(readonly owner: RecordOwner) {}

  /** `event`: pořadí události ve formuláři, null = osoba obecně. */
  open(event: number | null, index: number | null = null, files: File[] = [], paths: string[] = []) {
    const e = event === null ? null : this.owner.events()[event];
    const list = event === null ? (this.owner.general?.() ?? []) : (e?.citations ?? []);
    this.request = {
      place: { general: event === null, id: e?.id ?? null, kind: e?.kind ?? "", date: e?.date ?? "", place: e?.place ?? "", at: event ?? 0 },
      index,
      record: index === null ? emptyRecord() : ($state.snapshot(list[index]) as Citation),
      files,
      paths,
    };
  }

  /** Pořadí události, u které se okno otevřelo; -1 = osoba obecně, null = událost zmizela. */
  #find(p: Place): number | null {
    if (p.general) return -1;
    const events = this.owner.events();
    const by = (test: (e: EventData) => boolean) => {
      const i = events.findIndex(test);
      return i < 0 ? null : i;
    };
    if (p.id !== null) return by((e) => e.id === p.id);
    const at = events[p.at];
    if (at && at.id === null && at.kind === p.kind) return p.at;
    return by((e) => e.kind === p.kind && e.date === p.date && e.place === p.place) ?? by((e) => e.kind === p.kind);
  }

  /** Údaje formuláře pro „Zápis dokládá“. */
  facts(): OwnFact[] {
    const r = this.request;
    if (!r) return [];
    const here = this.#find(r.place);
    const key = recordKey(r.record);
    const has = (list: Citation[] | null | undefined) => !!key && !!list?.some((c) => recordKey(c) === key);
    const events = this.owner.events().flatMap((e, i): OwnFact[] => {
      const isHere = i === here;
      const filled = e.id !== null || e.date.trim() || e.place.trim() || e.description.trim();
      if (!isHere && !filled) return [];
      return [{ key: this.#key(e, i), kind: e.kind, date: e.date, place: e.place, description: e.description, here: isHere, checked: isHere || has(e.citations), citations: e.citations ?? [] }];
    });
    // událost, u které se okno otevřelo, je první
    events.sort((a, b) => Number(b.here) - Number(a.here));
    if (!this.owner.general) return events;
    const general: OwnFact = { key: "general", kind: null, date: "", place: "", description: "", here: here === -1, checked: here === -1 || has(this.owner.general()), citations: this.owner.general() };
    return general.here ? [general, ...events] : [...events, general];
  }

  #key(e: EventData, i: number): string {
    return e.id !== null ? `e${e.id}` : `n${i}:${e.kind}`;
  }

  save(result: RecordResult) {
    const r = this.request;
    if (!r) return;
    const events = this.owner.events();
    let here = this.#find(r.place);
    if (here === null) {
      // událost mezitím zmizela (prázdný řádek se neukládá): založí se znovu
      events.push({ ...emptyEvent(r.place.kind), date: r.place.date, place: r.place.place });
      here = events.length - 1;
    }
    const general = this.owner.general?.();
    const lists = [...events.map((e) => e.citations ?? []), ...(general ? [general] : [])].map((l) => $state.snapshot(l) as Citation[]);
    const at = here === -1 ? events.length : here;
    const checked = [...events.map((e, i) => (i === here ? result.here : result.own.has(this.#key(e, i)))), ...(general ? [here === -1 ? result.here : result.own.has("general")] : [])];
    // hlavní událost: ta, u které se okno otevřelo, jiná z formuláře, nebo mimo něj
    const mainAt = events.findIndex((e, i) => this.#key(e, i) === result.main);
    const main = result.main === undefined ? undefined : result.main === HERE ? at : mainAt < 0 ? null : mainAt;
    const next = applyRecord({ lists, here: at, index: r.index, saved: result.record, checked, elsewhere: result.elsewhere, detached: result.detached, picked: result.picked, main });
    events.forEach((e, i) => {
      if (next[i] !== lists[i]) e.citations = next[i];
    });
    if (general && next[events.length] !== lists[events.length]) this.owner.setGeneral?.(next[events.length]);
  }

  /** U kterých dalších údajů formuláře je tentýž zápis (druhy událostí, null = osoba obecně). */
  also(event: number | null, c: Citation): (string | null)[] {
    const key = recordKey(c);
    if (!key) return [];
    const out: (string | null)[] = this.owner.events().flatMap((e, i) => (i !== event && e.citations?.some((x) => recordKey(x) === key) ? [e.kind] : []));
    if (event !== null && this.owner.general?.().some((x) => recordKey(x) === key)) out.push(null);
    return out;
  }
}

const KEY = Symbol("recordHost");

/** Volá formulář při vytvoření. */
export function createRecordHost(owner: RecordOwner): RecordHost {
  const host = new RecordHost(owner);
  setContext(KEY, host);
  return host;
}

export function recordHost(): RecordHost | undefined {
  return getContext<RecordHost | undefined>(KEY);
}
