// Středy portrétů otevřeného rodokmenu. Jádro vrátí uložené; v portrétech, které se ještě
// neprohledaly, se obličej najde na pozadí a uloží do rodokmenu, takže se hledá jen jednou.
import { invoke } from "@tauri-apps/api/core";
import { SvelteMap } from "svelte/reactivity";
import { mediaUrl } from "$lib/labels";
import { faces } from "../faces/api";
import { headCenter, type Focus } from "./geometry";

interface Pending {
  media: number;
  stamp: string;
}

/** Nejdelší strana zmenšeniny pro hledání: na portrétu stačí a je to rychlé. */
const SIDE = 480;
/** Po kolika fotkách se výsledky uloží a ukážou. */
const BATCH = 8;
/** Přestávka mezi fotkami, aby program při prohledávání velkého rodokmenu nezpomalil. */
const PAUSE = 40;

const known = new SvelteMap<number, Focus & { media: number }>();
/** Portréty, které jsou právě vidět a střed ještě nemají: prohledají se přednostně. */
const wanted = new Set<number>();
/** Fotky, které nejdou zobrazit (chybějící odkazovaný soubor …): do zavření programu se nezkoušejí. */
const failed = new Set<string>();
const key = (p: Pending) => `${p.media}:${p.stamp}`;
let run = 0;

/** Kam míří portrét osoby; undefined, dokud se obličej nehledal. */
export function focusOf(person: { id: number; portrait: number | null }): Focus | undefined {
  const f = known.get(person.id);
  if (f && f.media === person.portrait) return f;
  if (person.portrait !== null) wanted.add(person.portrait);
  return undefined;
}

async function load(mine: number): Promise<Pending[] | null> {
  const r = await invoke<{ done: (Focus & { media: number; person: number })[]; pending: Pending[] }>("portrait_focuses");
  if (mine !== run) return null;
  const ids = new Set(r.done.map((f) => f.person));
  for (const id of [...known.keys()]) if (!ids.has(id)) known.delete(id);
  for (const { person, media, x, y, ratio } of r.done) {
    const old = known.get(person);
    // beze změny se nic nepřekresluje
    if (old && old.media === media && old.x === x && old.y === y && old.ratio === ratio) continue;
    known.set(person, { media, x, y, ratio });
    wanted.delete(media);
  }
  return r.pending.filter((p) => !failed.has(key(p)));
}

/** Zastaví hledání (rodokmen se zavřel nebo změnil). */
export function stop(): void {
  run++;
}

export function clear(): void {
  stop();
  known.clear();
  wanted.clear();
}

/** Načte středy a prohledá portréty, které je ještě nemají. */
export async function refresh(): Promise<void> {
  const mine = ++run;
  let pending = await load(mine);
  while (pending?.length) {
    pending.sort((a, b) => Number(wanted.has(b.media)) - Number(wanted.has(a.media)));
    const found: (Pending & { ratio: number; center: [number, number] | null })[] = [];
    for (const p of pending.slice(0, BATCH)) {
      await new Promise((r) => setTimeout(r, PAUSE));
      if (mine !== run) break;
      try {
        const { faces: list, ratio } = await faces.look(mediaUrl(p.media), SIDE);
        found.push({ ...p, ratio, center: headCenter(list.map((f) => f.rect)) });
      } catch {
        failed.add(key(p));
      }
    }
    // hotové se uloží, i když mezitím přišla úprava; výsledek pro jinou fotku jádro zahodí
    if (found.length) await invoke("save_portrait_focuses", { found });
    if (mine !== run) return;
    pending = await load(mine);
  }
}
