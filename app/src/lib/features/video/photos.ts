// Fotky v Životním příběhu: které se ukážou a kdy. Bez výběru je to prvních pár fotek
// v pořadí na kartě; vybrané fotky mají ve videu každá svůj čas, takže se žádná neztratí.
import type { LifePhoto } from "./types";

/** Nejvíc fotek v jednom videu. */
export const MAX_PHOTOS = 8;

/** Nejkratší čas (s), po který je vybraná fotka vidět. */
export const PHOTO_TIME = 1.4;

/** Fotky, které video ukáže; `picked` = výběr uživatele (null = automaticky). */
export function shownPhotos(all: LifePhoto[], picked: number[] | null): LifePhoto[] {
  return picked ? all.filter((p) => picked.includes(p.id)) : all.slice(0, MAX_PHOTOS);
}

/** Výběr po kliknutí na fotku; nad nejvyšší počet se nepřidá. */
export function togglePhoto(all: LifePhoto[], picked: number[] | null, id: number): number[] {
  const now = shownPhotos(all, picked).map((p) => p.id);
  if (now.includes(id)) return now.filter((x) => x !== id);
  return now.length < MAX_PHOTOS ? [...now, id] : now;
}

/** Za jak dlouho po události (s) přijde první fotka. */
const AFTER_EVENT = 0.6;

export interface Schedule {
  /** Kdy přijde která událost. */
  events: number[];
  /** Kdy se objeví která fotka. */
  photos: number[];
  end: number;
}

/**
 * Rozvrh videa s vybranými fotkami. Každá událost má díl aspoň `slot` a fotky z doby do
 * další události se ukážou po ní jedna po druhé, takže u každé běží její rok.
 * Oba seznamy roků jsou seřazené, fotky leží mezi první a poslední událostí.
 */
export function lifeSchedule(events: number[], photos: number[], slot: number, start: number): Schedule {
  const out: Schedule = { events: [], photos: [], end: start };
  for (const k of events.keys()) {
    out.events.push(out.end);
    const from = out.photos.length;
    let t = out.end + AFTER_EVENT;
    const next = events[k + 1] ?? Infinity;
    while (out.photos.length < photos.length && photos[out.photos.length] < next) {
      out.photos.push(t);
      t += PHOTO_TIME;
    }
    out.end = Math.max(out.end + slot, out.photos.length > from ? t : 0);
  }
  return out;
}
