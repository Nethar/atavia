// Rychlý skok: co se hledá (osoby po slovech jako v seznamu, funkce z nabídek) a co
// bylo naposledy otevřené. Funkce se berou z rozložení nabídek, takže nová funkce
// se tu ukáže sama.
import { fold, matches, searchWords } from "$lib/peopleList";
import type { MenuEntry, TopMenu } from "$lib/menu/types";
import type { PersonSummary } from "$lib/types";

/** Příkaz z nabídky: název, cesta v nabídkách a akce. */
export interface Command {
  label: string;
  path: string;
  title?: string;
  /** Další slova, podle kterých se najde (synonyms.ts). */
  words?: string;
  shortcut?: string;
  action: () => void;
}

/** Všechny dostupné příkazy z nabídek (i z podnabídek), kromě samotného rychlého skoku; `synonyms` podle id funkce nebo příkazu. */
export function commands(menus: TopMenu[], synonyms: Record<string, string> = {}, skip = "jump"): Command[] {
  const out: Command[] = [];
  const walk = (entries: MenuEntry[], path: string) => {
    for (const e of entries) {
      if (e.separator || e.disabled || e.id === skip) continue;
      if (e.submenu) walk(e.submenu, `${path} › ${e.label}`);
      else if (e.action) out.push({ label: e.detail ? `${e.label} — ${e.detail}` : e.label, path, title: e.title, words: synonyms[e.feature ?? e.id ?? ""], shortcut: e.shortcut, action: e.action });
    }
  };
  for (const m of menus) walk(m.items, m.label);
  return out;
}

/** Příkazy, ve kterých jsou všechna slova (v názvu, cestě, popisu nebo synonymech); shoda v názvu má přednost. */
export function findCommands(list: Command[], query: string, max = 6): Command[] {
  const words = searchWords(query);
  if (!words.length) return [];
  const scored = list
    .map((c) => {
      const name = fold(c.label);
      const all = fold(`${c.label} ${c.path} ${c.title ?? ""}`);
      const more = fold(c.words ?? "");
      // synonymum jen od začátku slova, ať pár písmen jména nenajde půlku programu
      const synonym = (w: string) => ` ${more}`.includes(` ${w}`);
      if (!words.every((w) => all.includes(w) || synonym(w))) return null;
      const score = words.filter((w) => name.includes(w)).length * 2 + (name.startsWith(words[0]) || more.startsWith(words[0]) ? 1 : 0);
      return { c, score };
    })
    .filter((x): x is { c: Command; score: number } => !!x);
  return scored.sort((a, b) => b.score - a.score).slice(0, max).map((x) => x.c);
}

/**
 * Osoby a funkce zároveň: „dvořák mapa“ najde Dvořáky i Mapu. Když nic nevyhovuje všem
 * slovům, zkusí funkce po jednotlivých slovech a k nim osoby se zbylými slovy. Bez nalezené funkce
 * se osoby jen podle části slov nenabízejí: „havíř 1871“ patří do hledání v údajích.
 */
export function findBoth(people: PersonSummary[], list: Command[], query: string): { people: PersonSummary[]; commands: Command[] } {
  const words = searchWords(query);
  let ps = findPeople(people, query);
  let cs = findCommands(list, query);
  if (!cs.length && words.length > 1) {
    const seen = new Set<Command>();
    for (const w of words.filter((w) => w.length >= 3)) for (const c of findCommands(list, w, 3)) seen.add(c);
    cs = [...seen].slice(0, 6);
    if (!ps.length && cs.length) {
      const some = words.filter((w) => people.some((p) => matches(p, [w])));
      if (some.length) ps = findPeople(people, some.join(" "));
    }
  }
  return { people: ps, commands: cs };
}

/** Osoby, které vyhovují všem slovům. */
export function findPeople(people: PersonSummary[], query: string, max = 8): PersonSummary[] {
  const words = searchWords(query);
  if (!words.length) return [];
  const out: PersonSummary[] = [];
  for (const p of people) {
    if (matches(p, words)) out.push(p);
    if (out.length >= max) break;
  }
  return out;
}

// ---- naposledy otevřené ----
const KEY = "atavia.jump.recent";
export type Recent = { person: number } | { command: string };

export function recentList(): Recent[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v : [];
  } catch {
    return [];
  }
}

export function remember(r: Recent) {
  const same = (a: Recent) => ("person" in a && "person" in r ? a.person === r.person : "command" in a && "command" in r && a.command === r.command);
  localStorage.setItem(KEY, JSON.stringify([r, ...recentList().filter((a) => !same(a))].slice(0, 8)));
}
