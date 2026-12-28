// Zjednodušený strom okna Co přibylo: výchozí osoba dole, nad ní jen předci, kde se něco našlo.
// Vejde-li se, je úplný. Jinak ukáže přehled: větve, které nejvíc povyrostly; skryté předky
// spočítá číslo na boxu jejich potomka a kliknutí je rozbalí.
import type { NewsFact, NewsNode, NewsReport } from "./types";

/**
 * Širší strom je v okně i na papíře nečitelný; vysoký strom zmenší už výška, ten smí být širší
 * (poměr stran plochy v okně).
 */
const WIDE = 1750;
export const excess = (l: { width: number; height: number }) => l.width / Math.max(WIDE, 2.6 * l.height);

export interface Item {
  id: number;
  node: NewsNode;
  /** Přibylo něco u osoby samé, nebo je nově doložená její svatba? */
  changed: boolean;
  /** Skrytí předci: kolik je z nich nových a u kolika přibyly jen údaje. */
  hidden: { fresh: number; gained: number };
}

/** Box a boxy nad ním (otec vlevo). */
export interface Branch {
  item: Item;
  up: Branch[];
  /** Svatba lidí v `up`. */
  marriage?: NewsFact;
}

export interface Box { item: Item; x: number; y: number; w: number; h: number }
export interface Link { d: string; unverified: boolean }
export interface Pill { fact: NewsFact; x: number; y: number; w: number; child: number }
export interface NewsLayout { boxes: Box[]; links: Link[]; pills: Pill[]; width: number; height: number }

/** Kolik naposledy skrytých větviček se zkusí vrátit. */
const REFILL = 200;

const isFresh = (n: NewsNode) => n.status !== "known";

/** Větev nových předků: souvislá skupina, která roste z jednoho známého člověka. */
export interface Growth { root: NewsNode; members: NewsNode[] }

/** Rodiče podle dítěte, otec první. */
function parentsOf(nodes: NewsNode[]): (n: NewsNode) => NewsNode[] {
  const parents = new Map<number, NewsNode[]>();
  for (const n of nodes) if (n.child !== null) parents.set(n.child, [...(parents.get(n.child) ?? []), n]);
  for (const p of parents.values()) p.sort((a, b) => Number(a.mother) - Number(b.mother));
  return (n) => parents.get(n.person.id) ?? [];
}

/** Nové větve od největší. */
export function growths(nodes: NewsNode[]): Growth[] {
  const above = parentsOf(nodes);
  const byId = new Map(nodes.map((n) => [n.person.id, n]));
  const collect = (n: NewsNode): NewsNode[] => [n, ...above(n).filter(isFresh).flatMap(collect)];
  return nodes
    .filter((n) => isFresh(n) && !(n.child !== null && isFresh(byId.get(n.child)!)))
    .map((root) => ({ root, members: collect(root) }))
    .sort((a, b) => b.members.length - a.members.length);
}

/**
 * Strom z předků. `widthOver` řekne, kolikrát je strom širší, než se vejde; dokud je to víc než 1,
 * ubírají se větvičky (`all` = nic neskrývat). `open` jsou lidé, jejichž skryté předky uživatel rozbalil.
 */
export function branches(news: NewsReport["news"], widthOver: (b: Branch) => number, all: boolean, open: ReadonlySet<number>): Branch | null {
  const root = news.nodes.find((n) => n.child === null);
  if (!root) return null;
  const above = parentsOf(news.nodes);
  const weddings = new Map(news.unions.map((u) => [u.child, u.marriage]));
  const changed = (n: NewsNode) =>
    isFresh(n) || n.parent_verified || !!n.birth.gain || !!n.death.gain || (n.child !== null && !!weddings.get(n.child)?.gain);
  const subtree = (n: NewsNode): NewsNode[] => [n, ...above(n).flatMap(subtree)];

  const hidden = new Set<number>();
  const build = (n: NewsNode, opened: ReadonlySet<number>): Branch => {
    const id = n.person.id;
    const up = above(n).filter((p) => opened.has(id) || !hidden.has(p.person.id));
    const away = above(n).filter((p) => !up.includes(p)).flatMap(subtree);
    const marriage = weddings.get(id);
    return {
      item: { id, node: n, changed: n.child !== null && changed(n), hidden: { fresh: away.filter(isFresh).length, gained: away.filter((x) => !isFresh(x) && changed(x)).length } },
      up: up.map((p) => build(p, opened)),
      marriage: marriage && up.length === 2 && (marriage.gain || up.some(isFresh)) ? marriage : undefined,
    };
  };
  if (all) return build(root, open);

  const groups = growths(news.nodes);
  const groupOf = new Map(groups.flatMap((g) => g.members.map((m) => [m.person.id, g] as const)));
  const none = new Set<number>();
  for (let tree = build(root, none), over = widthOver(tree); over > 1; tree = build(root, none), over = widthOver(tree)) {
    // větvičky: řada předků bez rozvětvení, vedle které má dítě ještě druhého rodiče
    const shown = new Map<Growth, number>();
    const twigs: { id: number; child: number | null; group?: Growth; depth: number; known: number }[] = [];
    const walk = (b: Branch, depth: number, fork: boolean): { group?: Growth; known: number } | null => {
      const group = groupOf.get(b.item.id);
      if (group) shown.set(group, (shown.get(group) ?? 0) + 1);
      const ups = b.up.map((u) => walk(u, depth + 1, b.up.length > 1));
      if (ups.length > 1 || ups[0] === null) return null;
      const twig = { group: group ?? ups[0]?.group, known: (ups[0]?.known ?? 0) + (group ? 0 : 1) };
      if (fork) twigs.push({ id: b.item.id, child: b.item.node.child, depth, ...twig });
      return twig;
    };
    walk(tree, 0, false);
    if (!twigs.length) break;
    // malé větve ubývají první, velké si nechají větší díl místa; v jedné větvi od nejvzdálenějších
    // z každého prarodiče s novým předkem aspoň něco zůstane, aby nezmizela celá jedna strana
    const weight = ({ group: g, depth }: { group?: Growth; depth: number }) => (g ? g.members.length ** 1.5 / shown.get(g)! + (depth <= 2 ? 1e6 : 0) : 0);
    twigs.sort((x, y) => weight(x) - weight(y) || y.depth - x.depth || y.known - x.known);
    // matka má v seznamu sourozence za otcem, ze dvou stejných se skryje ona
    const first = twigs[0];
    const same = twigs.filter((x) => x.group === first.group && x.depth === first.depth && x.known === first.known);
    const last = same[same.length - 1];
    hidden.add(last.id);
    // obrovský strom ubývá po čtvrtinách, jinak by se rozmisťoval tisíckrát; jeden rodič vždy zbude
    const children = new Set([last.child]);
    if (over > 3) {
      for (const x of twigs.slice(0, twigs.length / 4)) {
        if (!children.has(x.child)) hidden.add(x.id);
        children.add(x.child);
      }
    }
  }
  // co se skrylo zbytečně (po čtvrtinách, nebo to zastínila větší větvička), se vrátí, dokud je místo
  for (const id of [...hidden].reverse().slice(0, REFILL)) {
    hidden.delete(id);
    if (widthOver(build(root, none)) > 1) hidden.add(id);
  }
  return build(root, open);
}

const GAP_X = 12;
/** Mezera mezi generacemi, s řádkem svatby větší. */
const GAP_Y = 26;
export const PILL_H = 20;
const PILL_ROOM = 30;

/** Rozmístí boxy. Rozměry boxu a šířku řádku svatby dodá volající (podle písma). */
export function place(tree: Branch, sizeOf: (i: Item) => { w: number; h: number }, pillWidth: (f: NewsFact) => number): NewsLayout {
  // výšky řad a mezer nad nimi
  const rows: { h: number; pill: boolean }[] = [];
  const measure = (b: Branch, depth: number) => {
    const row = (rows[depth] ??= { h: 0, pill: false });
    row.h = Math.max(row.h, sizeOf(b.item).h);
    row.pill ||= !!b.marriage;
    b.up.forEach((u) => measure(u, depth + 1));
  };
  measure(tree, 0);
  // dolní okraj každé řady (osa y míří dolů, výchozí osoba je nejníž)
  const bottom: number[] = [];
  let y = 0;
  rows.forEach((r, i) => {
    bottom[i] = y;
    y -= r.h + GAP_Y + (r.pill ? PILL_ROOM : 0);
  });

  const out: NewsLayout = { boxes: [], links: [], pills: [], width: 0, height: 0 };
  interface Part { boxes: Box[]; shapes: { move: (dx: number) => void }[]; cx: number; left: number[]; right: number[] }
  const lines: { child: number; top: number; bus: number; parents: { x: number; y: number; unverified: boolean }[] }[] = [];

  const layout = (b: Branch, depth: number): Part => {
    const { w, h } = sizeOf(b.item);
    const ups = b.up.map((u) => layout(u, depth + 1));
    // větve vedle sebe tak těsně, jak dovolí jejich obrysy
    ups.forEach((part, i) => {
      if (!i) return;
      const before = ups[i - 1];
      let dx = -Infinity;
      part.left.forEach((l, row) => before.right[row] !== undefined && (dx = Math.max(dx, before.right[row] + GAP_X - l)));
      shift(part, dx);
    });
    const cx = ups.length ? (ups[0].cx + ups[ups.length - 1].cx) / 2 : 0;
    const box: Box = { item: b.item, x: cx - w / 2, y: bottom[depth] - h, w, h };
    const part: Part = { boxes: [box, ...ups.flatMap((u) => u.boxes)], shapes: ups.flatMap((u) => u.shapes), cx, left: [], right: [] };
    part.left[depth] = box.x;
    part.right[depth] = box.x + w;
    for (const u of ups) {
      u.left.forEach((l, row) => (part.left[row] = Math.min(part.left[row] ?? Infinity, l)));
      u.right.forEach((r, row) => (part.right[row] = Math.max(part.right[row] ?? -Infinity, r)));
    }
    if (ups.length) {
      const base = bottom[depth + 1];
      const line = {
        child: cx,
        top: box.y,
        bus: base + GAP_Y / 2,
        parents: ups.map((u, i) => {
          return { x: u.cx, y: base, unverified: b.up[i].item.node.unverified };
        }),
      };
      lines.push(line);
      part.shapes.push({ move: (dx) => ((line.child += dx), line.parents.forEach((p) => (p.x += dx))) });
      if (b.marriage) {
        const pw = pillWidth(b.marriage);
        const pill: Pill = { fact: b.marriage, x: cx - pw / 2, y: line.bus + 8, w: pw, child: b.item.id };
        out.pills.push(pill);
        part.shapes.push({ move: (dx) => (pill.x += dx) });
      }
    }
    return part;
  };
  const shift = (p: Part, dx: number) => {
    p.boxes.forEach((b) => (b.x += dx));
    p.shapes.forEach((s) => s.move(dx));
    p.cx += dx;
    p.left.forEach((l, i) => (p.left[i] = l + dx));
    p.right.forEach((r, i) => (p.right[i] = r + dx));
  };

  const all = layout(tree, 0);
  // levý horní roh do [0, 0]
  const edges = (f: (b: { x: number; w: number }) => number) => [...all.boxes, ...out.pills].map(f);
  const minX = Math.min(...edges((b) => b.x));
  const minY = Math.min(...all.boxes.map((b) => b.y));
  shift(all, -minX);
  all.boxes.forEach((b) => (b.y -= minY));
  out.pills.forEach((p) => (p.y -= minY));
  out.boxes = all.boxes;
  out.width = Math.max(...edges((b) => b.x + b.w));
  out.height = -minY;
  const r = (v: number) => Math.round(v * 10) / 10;
  for (const l of lines) {
    const bus = l.bus - minY;
    out.links.push({ d: `M${r(l.child)} ${r(l.top - minY)}V${r(bus)}`, unverified: false });
    for (const p of l.parents) out.links.push({ d: `M${r(l.child)} ${r(bus)}H${r(p.x)}V${r(p.y - minY)}`, unverified: p.unverified });
  }
  return out;
}

/** Popisek nad novou větví: jen tam, kde nic nepřekryje. */
export interface Caption { text: string; x: number; y: number }
export function captions(l: NewsLayout, groups: { ids: ReadonlySet<number>; text: string }[], widthOf: (s: string) => number): Caption[] {
  const H = 18;
  const out: (Caption & { w: number })[] = [];
  for (const g of groups) {
    const own = l.boxes.filter((b) => g.ids.has(b.item.id));
    if (!own.length) continue;
    const top = Math.min(...own.map((b) => b.y));
    const row = own.filter((b) => b.y === top);
    const w = widthOf(g.text);
    const centers = [(row[0].x + row[row.length - 1].x + row[row.length - 1].w) / 2, row[0].x + w / 2, row[row.length - 1].x + row[row.length - 1].w - w / 2];
    // nad boxem je místo i na číslo skrytých předků
    const y = top - 18;
    const free = (x: number) =>
      x - w / 2 >= -4 && x + w / 2 <= l.width + 4 &&
      ![...l.boxes, ...l.pills.map((p) => ({ ...p, h: PILL_H }))].some((b) => b.x < x + w / 2 + 6 && b.x + b.w > x - w / 2 - 6 && b.y - 13 < y + 4 && b.y + b.h > y - H) &&
      !out.some((c) => Math.abs(c.x - x) < (c.w + w) / 2 + 10 && Math.abs(c.y - y) < H) &&
      !l.links.some((k) => crosses(k.d, x - w / 2 - 4, x + w / 2 + 4, y - H, y + 4));
    const x = centers.find(free);
    if (x !== undefined) out.push({ text: g.text, x, y, w });
  }
  return out;
}

/** Prochází spojnice (M x y V y H x V y) obdélníkem? */
function crosses(d: string, x1: number, x2: number, y1: number, y2: number): boolean {
  const [, mx, my, rest] = d.match(/^M([-\d.]+) ([-\d.]+)(.*)$/)!;
  let [x, y] = [Number(mx), Number(my)];
  for (const [, c, v] of rest.matchAll(/([HV])([-\d.]+)/g)) {
    const [nx, ny] = c === "H" ? [Number(v), y] : [x, Number(v)];
    if (Math.max(x, nx) > x1 && Math.min(x, nx) < x2 && Math.max(y, ny) > y1 && Math.min(y, ny) < y2) return true;
    [x, y] = [nx, ny];
  }
  return false;
}
