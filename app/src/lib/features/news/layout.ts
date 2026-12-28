// Zjednodušený strom okna Co přibylo: výchozí osoba dole, nad ní jen předci, kde se něco našlo.
// Dlouhé řady předků beze změny a velké množství nových předků se sbalí do jednoho boxu.
import type { NewsFact, NewsNode, NewsReport } from "./types";

/** Tolik předků se vejde čitelně celých, delší řady se samy zkrátí. */
export const LONG = 24;
/** Nad tolik boxů se sbalí i vzdálenější noví předci. */
const MANY = 60;

export type Item =
  | { kind: "person"; id: number; node: NewsNode; detail: boolean }
  /** Řada předků beze změny. */
  | { kind: "fold"; id: number; count: number }
  /** Sbalení noví předci. */
  | { kind: "more"; id: number; count: number };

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

/** Je na osobě něco nového? */
export const changed = (n: NewsNode) => n.status !== "known" || n.parent_verified || !!n.birth.gain || !!n.death.gain;

/** Strom z předků; `open` jsou rozbalené boxy (podle osoby, která v nich je první). */
export function branches(news: NewsReport["news"], shorten: boolean, open: ReadonlySet<number>): Branch | null {
  const parents = new Map<number, NewsNode[]>();
  for (const n of news.nodes) if (n.child !== null) parents.set(n.child, [...(parents.get(n.child) ?? []), n]);
  for (const p of parents.values()) p.sort((a, b) => Number(a.mother) - Number(b.mother));
  const weddings = new Map(news.unions.map((u) => [u.child, u.marriage]));
  const root = news.nodes.find((n) => n.child === null);
  if (!root) return null;
  const above = (n: NewsNode) => parents.get(n.person.id) ?? [];
  const size = (n: NewsNode): number => above(n).reduce((sum, p) => sum + size(p), 1);

  /** `limit`: kolik nových generací za sebou se ještě ukáže. */
  const build = (n: NewsNode, limit: number, fresh: number): Branch => {
    const id = n.person.id;
    const up = above(n);
    const marriage = weddings.get(id);
    const branch: Branch = { item: { kind: "person", id, node: n, detail: n.child !== null && changed(n) }, up: [] };
    if (marriage && up.length === 2 && (marriage.gain || up.some((p) => p.status !== "known"))) branch.marriage = marriage;
    if (fresh >= limit && up.length && up.every((p) => p.status !== "known") && !open.has(id)) {
      const count = up.reduce((sum, p) => sum + size(p), 0);
      if (count > 2) {
        branch.up = [{ item: { kind: "more", id, count }, up: [] }];
        branch.marriage = undefined;
        return branch;
      }
    }
    branch.up = up.map((p) => step(p, limit, p.status === "known" ? 0 : fresh + 1));
    return branch;
  };

  /** Předek `n`, nebo zkrácená řada, která jím začíná. */
  const step = (n: NewsNode, limit: number, fresh: number): Branch => {
    // rodiče výchozí osoby zůstanou, aby bylo vidět, na čí straně větev je
    if (shorten && n.child !== root.person.id && !open.has(n.person.id)) {
      const run: NewsNode[] = [];
      let at = n;
      while (!changed(at) && above(at).length === 1 && !changed(above(at)[0]) && !weddings.get(at.person.id)?.gain) {
        run.push(at);
        at = above(at)[0];
      }
      // jednu osobu nemá smysl schovávat, box by zabral stejně místa
      if (run.length > 1) {
        return { item: { kind: "fold", id: n.person.id, count: run.length }, up: [build(at, limit, fresh)] };
      }
    }
    return build(n, limit, fresh);
  };

  const boxes = (b: Branch): number => b.up.reduce((sum, u) => sum + boxes(u), 1);
  const start = root.status === "known" ? 0 : 1;
  let tree = build(root, Infinity, start);
  for (let limit = 6; limit >= 1 && boxes(tree) > MANY; limit--) tree = build(root, limit, start);
  return tree;
}

const GAP_X = 18;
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
          const item = b.up[i].item;
          return { x: u.cx, y: base, unverified: item.kind === "person" && item.node.unverified };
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
