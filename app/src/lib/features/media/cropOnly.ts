// „Nechat jen výřezy“: typy z jádra a co výběr v okně způsobí.
import type { ImageFrame } from "$lib/types";
import type { ImageUse } from "../merge-trees/images";

export interface CropImage {
  media: number;
  title: string;
  size: number;
  /** Jen odkaz na soubor na disku. */
  linked: boolean;
  role: "page" | "crop" | "unknown";
  frame: ImageFrame | null;
  /** Jde zobrazit (PDF ne). */
  shown: boolean;
  /** Kde jinde se snímek používá. */
  elsewhere: ImageUse[];
}

export interface CropRecord {
  record: number;
  way: "keep" | "cut" | "unsure";
  uses: ImageUse[];
  images: CropImage[];
}

export interface CropPlan {
  records: CropRecord[];
  pages_only: ImageUse[];
  locked: number;
  /** Před odebráním se uloží záloha (přenosná verze zálohy nedělá). */
  backup: boolean;
}

export interface CropOrder {
  record: number;
  remove: number[];
  cut: number[];
}

/** Snímky, které mají podle uživatele zůstat, u zápisů s nejistým výřezem. */
export type Kept = Record<number, number[]>;

/** Co se u zápisu provede; `null`, když zatím není co. */
export function orderOf(r: CropRecord, kept: Kept): CropOrder | null {
  const pages = r.images.filter((i) => i.role === "page").map((i) => i.media);
  if (r.way === "cut") return { record: r.record, remove: [], cut: pages };
  if (r.way === "keep") return { record: r.record, remove: pages, cut: [] };
  const stay = kept[r.record] ?? [];
  // co nejde zobrazit (PDF), není strana ani výřez a zůstane
  const remove = r.images.filter((i) => i.shown && !stay.includes(i.media)).map((i) => i.media);
  return stay.length && remove.length ? { record: r.record, remove, cut: [] } : null;
}

/** Zápisy, od kterých snímek zmizí. */
function leaving(orders: CropOrder[]): Map<number, Set<number>> {
  const out = new Map<number, Set<number>>();
  for (const o of orders)
    for (const media of [...o.remove, ...o.cut]) out.set(media, (out.get(media) ?? new Set()).add(o.record));
  return out;
}

/** Kde snímek zůstane, když se vybrané zápisy provedou. */
export function staysAt(image: CropImage, orders: CropOrder[]): ImageUse[] {
  const gone = leaving(orders).get(image.media);
  return image.elsewhere.filter((u) => u.record === null || !gone?.has(u.record));
}

/** Kolik bajtů mají snímky, které se smažou úplně. */
export function freed(records: CropRecord[], orders: CropOrder[]): number {
  const gone = leaving(orders);
  const counted = new Set<number>();
  let bytes = 0;
  for (const r of records)
    for (const i of r.images) {
      if (counted.has(i.media) || !gone.get(i.media)?.has(r.record)) continue;
      if (i.elsewhere.some((u) => u.record === null || !gone.get(i.media)?.has(u.record))) continue;
      counted.add(i.media);
      bytes += i.size;
    }
  return bytes;
}
