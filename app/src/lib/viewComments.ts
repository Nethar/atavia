// Komentáře při novém rozmístění upraveného stromu: rámečky „otec neznámý“ dostanou místo
// rodiče, ostatní komentáře se posunou s osobou, ke které patří, a nic nepřekryjí.
import type { TreeFamily } from "./types";

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}
export type Keyed = Rect & { key: string };

/** Komentář „otec neznámý“ jako druhý rodič: vedle matky, nebo nad dítětem bez zapsané matky. */
export interface FatherSpot {
  key: string;
  /** Osoba na ploše, ke které vede čára. */
  person: number;
  /** Rodina matky, do které otec patří; chybí = stojí nad osobou. */
  family?: TreeFamily;
}

/**
 * Najde místa pro komentáře „otec neznámý“ (`fathers`: komentář a osoba, ke které vede čára).
 * Komentář, který už žádnému chybějícímu otci neodpovídá, vynechá (posune se jako ostatní).
 */
export function fatherSpots(
  fathers: { comment: Keyed; person: number; box: Rect }[],
  families: TreeFamily[],
  shown: (person: number) => boolean,
  flagged: Set<number>,
): FatherSpot[] {
  const used = new Set<number>();
  const above = new Set<number>();
  const out: FatherSpot[] = [];
  for (const { comment, person, box } of fathers) {
    const beside = families
      .filter((f) => !used.has(f.id) && (f.partner1 === person ? f.partner2 : f.partner2 === person ? f.partner1 : person) === null && f.children.some(shown))
      .sort((a, b) => Number(b.children.some((c) => flagged.has(c))) - Number(a.children.some((c) => flagged.has(c))))[0];
    const parents = families.filter((f) => f.children.includes(person)).flatMap((f) => [f.partner1, f.partner2]);
    const over = !above.has(person) && !parents.some((p) => p !== null && shown(p));
    if (over && (!beside || comment.y + comment.h / 2 < box.y)) {
      above.add(person);
      out.push({ key: comment.key, person });
    } else if (beside) {
      used.add(beside.id);
      out.push({ key: comment.key, person, family: beside });
    }
  }
  return out;
}

/** Nejmenší odstup posunutého komentáře od boxů a ostatních komentářů. */
const GAP = 8;
/** Komentář bez čáry patří k boxu, je-li od něj nejvýš takhle daleko. */
const NEAR = 64;

const collide = (a: Rect, b: Rect) => a.x < b.x + b.w + GAP && b.x < a.x + a.w + GAP && a.y < b.y + b.h + GAP && b.y < a.y + a.h + GAP;

const distance = (a: Rect, b: Rect) =>
  Math.hypot(Math.max(0, a.x - b.x - b.w, b.x - a.x - a.w), Math.max(0, a.y - b.y - b.h, b.y - a.y - a.h));

/** Nejbližší místo k `r`, kde nepřekryje žádnou z překážek (hledá po 8 bodech v rostoucích čtvercích). */
export function freeRect(r: Rect, obstacles: Rect[]): Rect {
  const free = (c: Rect) => !obstacles.some((o) => collide(c, o));
  if (free(r)) return r;
  const step = 8;
  for (let ring = 1; ring < 1000; ring++) {
    let best: Rect | undefined;
    let bestD = Infinity;
    for (let i = -ring; i <= ring; i++) {
      for (let j = -ring; j <= ring; j += Math.abs(i) === ring ? 1 : 2 * ring) {
        const c = { ...r, x: r.x + i * step, y: r.y + j * step };
        const d = Math.hypot(i, j);
        if (d < bestD && free(c)) [best, bestD] = [c, d];
      }
    }
    if (best) return best;
  }
  return r;
}

function bounds(rs: Rect[]) {
  return {
    x0: Math.min(...rs.map((r) => r.x)),
    x1: Math.max(...rs.map((r) => r.x + r.w)),
    y0: Math.min(...rs.map((r) => r.y)),
    y1: Math.max(...rs.map((r) => r.y + r.h)),
  };
}

/** Poloha úseku (začátek, délka) vůči novému rozsahu: od téhož okraje, uvnitř od středu. */
function alongAxis(at: number, size: number, [a0, a1]: [number, number], [b0, b1]: [number, number]): number {
  if (at + size <= a0) return b0 - (a0 - at);
  if (at >= a1) return b1 + (at - a1);
  return at + (b0 + b1 - a0 - a1) / 2;
}

/**
 * Nová poloha komentářů. Komentář spojený čárou se posune s osobou na druhém konci (z více
 * s nejbližší; čára může vést i přes jiný komentář), komentář bez čáry s nejbližším boxem.
 * Když u žádného boxu není (třeba nadpis), drží se okraje nebo středu celého stromu.
 * `before` a `after` jsou boxy a už umístěné komentáře se stejnými klíči, `keepFree` další místa,
 * která nemá nic zakrýt (popisky svateb). `aside` jsou klíče rámečků „otec neznámý“, které se
 * do rozměrů stromu nepočítají (dosud mohly stát kdekoli).
 */
export function moveComments(
  comments: Keyed[],
  before: Map<string, Rect>,
  after: Map<string, Rect>,
  links: { from: string; to: string }[],
  keepFree: Rect[] = [],
  aside = new Set<string>(),
): Map<string, Rect> {
  const obstacles = [...after.values(), ...keepFree];
  const was = new Map(before);
  const now = new Map(after);
  const out = new Map<string, Rect>();
  const boxes = [...before.keys()].filter((k) => !aside.has(k));
  if (!boxes.length) return out;
  const old = bounds(boxes.map((k) => before.get(k)!));
  const fresh = bounds(boxes.map((k) => after.get(k)!));
  const nearest = (c: Rect, keys: string[]) =>
    keys.map((key) => ({ key, d: distance(c, was.get(key)!) })).sort((a, b) => a.d - b.d)[0];
  const put = (c: Keyed, x: number, y: number) => {
    const spot = freeRect({ x: Math.round(x), y: Math.round(y), w: c.w, h: c.h }, obstacles);
    obstacles.push(spot);
    was.set(c.key, c);
    now.set(c.key, spot);
    out.set(c.key, spot);
  };
  const follow = (c: Keyed, key: string) => put(c, c.x + now.get(key)!.x - was.get(key)!.x, c.y + now.get(key)!.y - was.get(key)!.y);

  let left = comments;
  // spojené čárou: nejdřív ty přímo u osob, pak ty, které vedou přes ně
  const linked = () => {
    for (let moved = true; moved; ) {
      moved = false;
      const ready = left
        .map((c) => ({ c, ends: links.flatMap((l) => (l.from === c.key ? [l.to] : l.to === c.key ? [l.from] : [])).filter((k) => now.has(k)) }))
        .filter((r) => r.ends.length);
      for (const { c, ends } of ready) {
        follow(c, nearest(c, ends).key);
        left = left.filter((o) => o !== c);
        moved = true;
      }
    }
  };
  linked();
  while (left.length) {
    const c = left[0];
    left = left.slice(1);
    const near = nearest(c, boxes);
    if (near.d <= NEAR) follow(c, near.key);
    else put(c, alongAxis(c.x, c.w, [old.x0, old.x1], [fresh.x0, fresh.x1]), alongAxis(c.y, c.h, [old.y0, old.y1], [fresh.y0, fresh.y1]));
    linked();
  }
  return out;
}
