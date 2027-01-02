// Uložená zobrazení stromů: volně rozmístěné boxy osob a komentáře,
// spojnice mezi osobami se kreslí samy podle vazeb v rodokmenu.
import { boxSize, normalizeStyle, savedTreeStyle, type BoxStyle } from "./boxStyle";
import { t } from "./i18n";
import { BADGE_R, BOX_H as DEFAULT_H, BOX_W as DEFAULT_W, farUnionLine, inUnionOrder, unionColor, unionDash, type BendHandle, type Edge, type Layout, type LayoutComment, type NodeBox } from "./treeLayout";
import type { TreeFamily, TreeGraph } from "./types";
import { childBars } from "./tree/childBars";
import { snapStart, type ChildLine } from "./tree/straightLine";
import { fatherSpots, moveComments, type Keyed, type Rect } from "./viewComments";

/**
 * Čísla svazků osob s více svazky: rodina → [osoba, pořadí od 1]. Počítají se jen svazky,
 * jejichž oba partneři jsou vidět; číslo dostane partner s více takovými svazky.
 */
export function unionBadges(families: TreeFamily[], shown: (id: number) => boolean): Map<number, [number, number]> {
  const list = new Map<number, TreeFamily[]>();
  for (const f of families) {
    if (f.partner1 === null || f.partner2 === null || !shown(f.partner1) || !shown(f.partner2)) continue;
    for (const p of [f.partner1, f.partner2]) {
      if (!list.has(p)) list.set(p, []);
      list.get(p)!.push(f);
    }
  }
  for (const [p, fs] of list) list.set(p, inUnionOrder(fs, p));
  const out = new Map<number, [number, number]>();
  for (const f of families) {
    if (f.partner1 === null || f.partner2 === null) continue;
    const n1 = list.get(f.partner1)?.length ?? 0;
    const n2 = list.get(f.partner2)?.length ?? 0;
    const hub = n2 > n1 ? f.partner2 : f.partner1;
    const n = list.get(hub) ?? [];
    if (n.length < 2) continue;
    out.set(f.id, [hub, n.indexOf(f) + 1]);
  }
  return out;
}

export interface ViewBox {
  key: string;
  person: number;
  x: number;
  y: number;
  color?: string;
  /** Barva rámečku (jako „okraj“ boxu v Ancestry 1). */
  border?: string;
  /** Barva písma. */
  ink?: string;
  bold?: boolean;
  italic?: boolean;
}

export interface ViewComment {
  key: string;
  text: string;
  x: number;
  y: number;
  color?: string;
}

export type LineStyle = "square" | "straight";

/**
 * Tvar ručně přidané čáry (jako v Ancestry 1): rovná, lomená (vodorovně a pak svisle),
 * dvakrát lomená se zlomem ve výšce `at` (svisle – vodorovně – svisle)
 * nebo ve vodorovné poloze `at` (vodorovně – svisle – vodorovně).
 */
export type ManualShape = "straight" | "elbow" | "vh" | "hv";

/** Ručně přidaná čára mezi dvěma boxy nebo komentáři (klíče `from`, `to`). */
export interface ViewLine {
  key: string;
  from: string;
  to: string;
  shape: ManualShape;
  /** Poloha zlomu dvakrát lomené čáry; chybí = uprostřed. */
  at?: number;
  color?: string;
}

export interface ViewOptions {
  /** Pravoúhlé, nebo přímé spojnice. */
  lines: LineStyle;
  /** Vlastní vzhled boxů zobrazení (bez něj vzhled stromů). */
  box?: BoxStyle;
}

export interface ViewData {
  version: 1;
  boxes: ViewBox[];
  comments: ViewComment[];
  options: ViewOptions;
  /**
   * Ručně posunuté zlomy pravoúhlých čar (jako „lomené čáry“ v Ancestry 1).
   * `c<svazek>`: výška vodorovné čáry k dětem jako vzdálenost nad nejvyšším dítětem,
   * `u<svazek>`: svislý úsek čáry mezi partnery jako podíl (0–1) vzdálenosti mezi nimi.
   * Chybějící klíč = zlom uprostřed.
   */
  bends?: Record<string, number>;
  /** Ručně přidané čáry (jen ty, které nevyplývají z vazeb v rodokmenu). */
  lines?: ViewLine[];
}

/** Barvy pozadí boxů a komentářů (světlé, aby text zůstal čitelný i v tisku). */
export const COLORS: { value: string; label: string }[] = [
  { value: "", get label() { return t().views.colors.none; } },
  { value: "#fff4c2", get label() { return t().views.colors.yellow; } },
  { value: "#ffe0c2", get label() { return t().views.colors.orange; } },
  { value: "#ffd6d6", get label() { return t().views.colors.red; } },
  { value: "#f3d9f7", get label() { return t().views.colors.purple; } },
  { value: "#d6e6ff", get label() { return t().views.colors.blue; } },
  { value: "#d4f2e4", get label() { return t().views.colors.green; } },
  { value: "#e4e6ea", get label() { return t().views.colors.gray; } },
];

/** Barvy čar, rámečků a písma (tmavší, aby byly vidět na bílém podkladu). */
export const INKS: { value: string; label: string }[] = [
  { value: "", get label() { return t().views.colors.none; } },
  { value: "#1d2025", get label() { return t().views.colors.black; } },
  { value: "#c62828", get label() { return t().views.colors.red; } },
  { value: "#d9730d", get label() { return t().views.colors.orange; } },
  { value: "#2e7d32", get label() { return t().views.colors.green; } },
  { value: "#1f5fbf", get label() { return t().views.colors.blue; } },
  { value: "#7b3fa0", get label() { return t().views.colors.purple; } },
  { value: "#7a7f87", get label() { return t().views.colors.gray; } },
];

const SHAPES: ManualShape[] = ["straight", "elbow", "vh", "hv"];
const HEX = /^#[0-9a-f]{6}$/i;
const color = (v: unknown): string | undefined => (typeof v === "string" && HEX.test(v) ? v : undefined);

export const GAP_X = 18;
export const GAP_Y = 64;
export const GRID = 8;

/** Nové zobrazení dostane vzhled boxů, který je právě nastavený u stromů, a ten si pak drží. */
export function emptyView(): ViewData {
  return { version: 1, boxes: [], comments: [], options: { lines: "square", box: savedTreeStyle() } };
}

/** Data ze souboru do tvaru, se kterým pracuje editor (chybějící části doplní). */
export function normalizeView(raw: unknown): ViewData {
  const d = (raw && typeof raw === "object" ? raw : {}) as Partial<ViewData>;
  const seen = new Set<number>();
  const boxes = (Array.isArray(d.boxes) ? d.boxes : [])
    .filter((b) => typeof b?.person === "number" && !seen.has(b.person) && seen.add(b.person))
    .map((b, i) => ({ ...b, key: b.key || `b${i}-${b.person}`, x: Number(b.x) || 0, y: Number(b.y) || 0 }));
  const comments = (Array.isArray(d.comments) ? d.comments : []).map((c, i) => ({
    ...c,
    key: c.key || `c${i}`,
    text: String(c.text ?? ""),
    x: Number(c.x) || 0,
    y: Number(c.y) || 0,
  }));
  const keys = new Set([...boxes.map((b) => b.key), ...comments.map((c) => c.key)]);
  const lines: ViewLine[] = (Array.isArray(d.lines) ? d.lines : [])
    .filter((l) => l && keys.has(l.from) && keys.has(l.to) && l.from !== l.to)
    .map((l, i) => ({
      key: l.key || `l${i}`,
      from: l.from,
      to: l.to,
      shape: SHAPES.includes(l.shape) ? l.shape : "straight",
      ...(typeof l.at === "number" && Number.isFinite(l.at) ? { at: l.at } : {}),
      ...(color(l.color) ? { color: l.color } : {}),
    }));
  const bends: Record<string, number> = {};
  for (const [k, v] of Object.entries(d.bends && typeof d.bends === "object" ? d.bends : {})) {
    if (/^[cu]\d+$/.test(k) && typeof v === "number" && Number.isFinite(v)) bends[k] = v;
  }
  return {
    version: 1,
    boxes,
    comments,
    ...(Object.keys(bends).length ? { bends } : {}),
    ...(lines.length ? { lines } : {}),
    options: {
      lines: d.options?.lines === "straight" ? "straight" : "square",
      ...(d.options?.box ? { box: normalizeStyle(d.options.box) } : {}),
    },
  };
}

let keyCounter = 0;
export function newKey(prefix: string): string {
  return `${prefix}${Date.now().toString(36)}${(keyCounter++).toString(36)}`;
}

/** Nejmenší odstup ručně posunutého zlomu od boxů. */
const BEND_MARGIN = 8;

function bendFraction(v: number | undefined): number {
  return v === undefined ? 0.5 : Math.min(0.9, Math.max(0.1, v));
}

/** Hodnota zlomu (do ViewData.bends) z polohy ukazatele při tažení úchytu. */
export function bendValue(h: BendHandle, x: number, y: number): number {
  if (h.axis === "x") return h.b === h.a ? 0.5 : bendFraction((x - h.a) / (h.b - h.a));
  return Math.round(h.a - y);
}

const LINE_H = 16;
const COMMENT_PAD = 10;
const COMMENT_CHARS = 34;

/** Rozdělí text komentáře na řádky (zalomí dlouhé řádky po slovech). */
export function commentLines(text: string): string[] {
  const out: string[] = [];
  for (const para of (text || " ").split("\n")) {
    let line = "";
    for (const word of para.split(/\s+/)) {
      if (!word) continue;
      if (line && (line + " " + word).length > COMMENT_CHARS) {
        out.push(line);
        line = word;
      } else line = line ? `${line} ${word}` : word;
    }
    out.push(line);
  }
  return out;
}

export function layoutComment(c: ViewComment): LayoutComment {
  const lines = commentLines(c.text);
  const longest = Math.max(6, ...lines.map((l) => l.length));
  return {
    key: c.key,
    x: c.x,
    y: c.y,
    w: Math.min(COMMENT_CHARS, longest) * 7 + 2 * COMMENT_PAD,
    h: lines.length * LINE_H + 2 * COMMENT_PAD - 4,
    lines,
    color: c.color,
  };
}

/** Mezera mezi boxy, do které se vejde popisek svatby. */
const LABEL_GAP = 60;

/** Jak daleko od vzdáleného partnera je číslo svazku: uprostřed mezery `gap` k sousednímu boxu. */
const farGap = (gap: number) => Math.max(GAP_X, Math.min(120, gap)) / 2;

/** Pravoúhlá čára k dětem jednoho svazku. */
interface Fork {
  family: number;
  parents: number[];
  ox: number;
  oy: number;
  tops: (readonly [number, number])[];
  minTop: number;
  /** Výška vodorovné čáry a nejvyšší místo, kde může být. */
  barY: number;
  free: number;
  /** Výšku určil uživatel. */
  fixed: boolean;
  tone?: string;
}

/** Čáry k dětem z různých svazků jedné osoby, které by ve stejné výšce splynuly, rozdělí do různých výšek. */
function spreadBars(forks: Fork[]) {
  const done = new Set<Fork>();
  for (const a of forks) {
    if (a.fixed || done.has(a)) continue;
    const group = forks.filter((b) => !b.fixed && !done.has(b) && b.minTop === a.minTop && (b === a || b.parents.some((p) => a.parents.includes(p))));
    for (const b of group) done.add(b);
    if (group.length < 2) continue;
    const bars = childBars(group.map((b) => ({ from: b.ox, kids: b.tops.map((t) => t[0]) })), a.barY, Math.max(...group.map((b) => b.free)), a.minTop - 12);
    if (new Set(bars).size > 1) group.forEach((b, i) => (b.barY = bars[i]));
  }
}

/** Rozvržení uloženého zobrazení pro plochu, tisk i export. */
export function viewLayout(data: ViewData, graph: TreeGraph | null, style?: BoxStyle, widths?: Map<number, number>): Layout {
  const { boxW: BOX_W, boxH: BOX_H } = style ? boxSize(style) : { boxW: DEFAULT_W, boxH: DEFAULT_H };
  /** Šířka boxu (při proměnné šířce podle textu osoby). */
  const W = (n: NodeBox) => n.w ?? BOX_W;
  const people = new Map((graph?.people ?? []).map((p) => [p.id, p]));
  const nodes: NodeBox[] = [];
  const at = new Map<number, NodeBox>();
  for (const b of data.boxes) {
    const person = people.get(b.person);
    if (!person) continue;
    const n: NodeBox = {
      key: b.key,
      person,
      x: b.x,
      y: b.y,
      root: false,
      hasParents: false,
      hasChildren: false,
      parentsShown: false,
      childrenShown: false,
      ...(widths?.has(b.person) ? { w: widths.get(b.person) } : {}),
      color: b.color || undefined,
      ...(b.border ? { border: b.border } : {}),
      ...(b.ink ? { ink: b.ink } : {}),
      ...(b.bold ? { bold: true } : {}),
      ...(b.italic ? { italic: true } : {}),
    };
    nodes.push(n);
    at.set(b.person, n);
  }
  // generace pro střídání pozadí boxů (Vzhled boxů)
  if (graph && style?.altGen) {
    const order = [...nodes].sort((p, q) => p.y - q.y || p.x - q.x).map((n) => n.person.id);
    const { level } = viewGenerations(order, graph);
    for (const n of nodes) n.gen = level.get(n.person.id);
  }
  const edges: Edge[] = [];
  const childLines: ChildLine[] = [];
  /** Čáry k dětem se společnou výškou, které se kreslí až po všech svazcích (aby u jedné osoby nesplynuly). */
  const forks: Fork[] = [];
  const straight = data.options.lines === "straight";
  const badges = unionBadges(graph?.families ?? [], (id) => at.has(id));
  /** Box, přes který by vedla vodorovná čára ve výšce y mezi x1 a x2 (kromě boxů a, b). */
  const crosses = (x1: number, x2: number, y: number, a: NodeBox, b: NodeBox) =>
    nodes.some((n) => n !== a && n !== b && n.x < x2 && n.x + W(n) > x1 && n.y < y && n.y + BOX_H > y);
  for (const f of graph?.families ?? []) {
    const parents = [f.partner1, f.partner2].map((p) => (p === null ? undefined : at.get(p))).filter((n): n is NodeBox => !!n);
    const kids = f.children.map((c) => at.get(c)).filter((n): n is NodeBox => !!n);
    if (!parents.length) continue;
    let ox: number;
    let oy: number;
    let bend: BendHandle | undefined;
    /** Spojnice pod boxy, vedle níž je mezi boxy místo na popisek svatby. */
    let roomy = false;
    const badge = badges.get(f.id);
    const tone = badge ? unionColor(badge[1]) : undefined;
    if (parents.length === 2) {
      const [a, b] = parents[0].x <= parents[1].x ? parents : [parents[1], parents[0]];
      const ax = a.x + W(a);
      const ay = a.y + BOX_H / 2;
      const bx = b.x;
      const by = b.y + BOX_H / 2;
      let d: string;
      let below: NodeBox | undefined;
      if (bx < ax) {
        // boxy nad sebou či přes sebe: spojnice mezi středy spodní a horní hrany
        const [t, u] = a.y <= b.y ? [a, b] : [b, a];
        d = `M${t.x + W(t) / 2},${t.y + BOX_H} L${u.x + W(u) / 2},${u.y}`;
        ox = (t.x + W(t) / 2 + u.x + W(u) / 2) / 2;
        oy = (t.y + BOX_H + u.y) / 2;
        // partner pod osobou (rozrod): děti vedou od spodního boxu, ne přes něj
        if (u.y >= t.y + BOX_H) below = u;
      } else if (Math.abs(ay - by) < BOX_H && crosses(ax, bx, Math.max(ay, by), a, b)) {
        // mezi partnery stojí jiný box (osoba s více svazky): spojnice pod boxy
        const hub = badge ? at.get(badge[0]) : undefined;
        const [hubBox, other] = hub === b ? [b, a] : [a, b];
        const { drop, start } = farUnionLine(badge?.[1] ?? 1, W(hubBox), GAP_Y);
        const low = Math.max(a.y, b.y) + BOX_H + drop;
        const side = other.x < hubBox.x ? -1 : 1;
        const hx = hubBox.x + W(hubBox) / 2 + side * start;
        const tx = other.x + W(other) / 2;
        d = `M${hx},${hubBox.y + BOX_H} V${low} H${tx} V${other.y + BOX_H}`;
        // číslo svazku v mezeře mezi partnerem a jeho sousedem (na straně k osobě)
        const row = nodes.filter((n) => n !== other && Math.abs(n.y - other.y) < BOX_H && (side < 0 ? n.x >= other.x + W(other) : n.x + W(n) <= other.x));
        const gap = Math.min(...row.map((n) => (side < 0 ? n.x - other.x - W(other) : other.x - n.x - W(n))));
        ox = side < 0 ? other.x + W(other) + farGap(gap) : other.x - farGap(gap);
        roomy = gap >= LABEL_GAP;
        oy = low;
      } else if (straight || ay === by) {
        d = `M${ax},${ay} L${bx},${by}`;
        ox = (ax + bx) / 2;
        oy = (ay + by) / 2;
      } else {
        const t = bendFraction(data.bends?.[`u${f.id}`]);
        const mx = ax + (bx - ax) * t;
        d = `M${ax},${ay} H${mx} V${by} H${bx}`;
        ox = mx;
        oy = (ay + by) / 2;
        bend = { key: `u${f.id}`, x: mx, y: oy, axis: "x", a: ax, b: bx };
      }
      edges.push({
        key: `u${f.id}`,
        d,
        union: true,
        ...unionDash(f.kind),
        family: f.id,
        mid: [ox, oy],
        ...(bend ? { bend } : {}),
        ...(badge ? { badge: badge[1], tone } : {}),
        ...(below ? { depthwise: true } : {}),
        ...(roomy ? { inward: [0, -1] as [number, number] } : {}),
      });
      if (below) {
        ox = below.x + W(below) / 2;
        oy = below.y + BOX_H;
      }
    } else {
      ox = parents[0].x + W(parents[0]) / 2;
      oy = parents[0].y + BOX_H;
    }
    if (!kids.length) continue;
    const tops = kids.map((k) => [k.x + W(k) / 2, k.y] as const);
    childLines.push({ from: ox, parents: parents.map((p) => p.key), kids: kids.map((k, i) => ({ key: k.key, x: tops[i][0] })) });
    ox = snapStart(ox, tops.map((t) => t[0]));
    if (straight) {
      let d = "";
      for (const [x, y] of tops) d += `M${ox},${oy} L${x},${y} `;
      edges.push({ key: `c${f.id}`, d: d.trim(), ...(tone ? { tone } : {}) });
    } else {
      const minTop = Math.min(...tops.map((t) => t[1]));
      const manual = data.bends?.[`c${f.id}`];
      let barY = minTop - GAP_Y / 2 > oy ? minTop - GAP_Y / 2 : (oy + minTop) / 2;
      // ručně posunutý zlom, jen pokud se vejde mezi rodiče a děti
      const fixed = manual !== undefined && minTop - oy > 2 * BEND_MARGIN;
      if (fixed) {
        barY = Math.min(minTop - BEND_MARGIN, Math.max(oy + BEND_MARGIN, minTop - manual));
      }
      const bottom = Math.max(...parents.map((p) => p.y + BOX_H));
      forks.push({ family: f.id, parents: parents.map((p) => p.person.id), ox, oy, tops, minTop, barY, free: Math.max(bottom, oy) + BADGE_R + 4, fixed, tone });
    }
  }
  spreadBars(forks);
  for (const { family, ox, oy, tops, minTop, barY, tone } of forks) {
    const xs = tops.map((t) => t[0]);
    const left = Math.min(ox, ...xs);
    const right = Math.max(ox, ...xs);
    let d = `M${ox},${oy} V${barY} M${left},${barY} H${right}`;
    for (const [x, y] of tops) d += ` M${x},${barY} V${y}`;
    const bend: BendHandle | undefined = barY > oy ? { key: `c${family}`, x: (left + right) / 2, y: barY, axis: "y", a: minTop, b: oy } : undefined;
    edges.push({ key: `c${family}`, d, ...(bend ? { bend } : {}), ...(tone ? { tone } : {}) });
  }
  const comments = data.comments.map(layoutComment);
  edges.push(...manualEdges(data, nodes, comments, BOX_W, BOX_H));

  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const r of [...nodes.map((n) => ({ x: n.x, y: n.y, w: W(n), h: BOX_H })), ...comments]) {
    minX = Math.min(minX, r.x);
    minY = Math.min(minY, r.y);
    maxX = Math.max(maxX, r.x + r.w);
    maxY = Math.max(maxY, r.y + r.h);
  }
  if (minX === Infinity) {
    minX = minY = 0;
    maxX = BOX_W;
    maxY = BOX_H;
  }
  return { nodes, edges, comments, childLines, minX, minY, width: maxX - minX, height: maxY - minY, boxW: BOX_W, boxH: BOX_H };
}

/** Úchyt zlomu ručně přidané čáry: klíč `m:<čára>`, hodnota je přímo souřadnice zlomu. */
export const MANUAL_BEND = "m:";

/** Ručně přidané čáry: vedou mezi středy boxů a komentářů jako v Ancestry 1 (boxy je zakryjí). */
function manualEdges(data: ViewData, nodes: NodeBox[], comments: LayoutComment[], w: number, h: number): Edge[] {
  const centers = new Map<string, [number, number]>();
  for (const n of nodes) centers.set(n.key, [n.x + (n.w ?? w) / 2, n.y + h / 2]);
  for (const c of comments) centers.set(c.key, [c.x + c.w / 2, c.y + c.h / 2]);
  const out: Edge[] = [];
  for (const l of data.lines ?? []) {
    const a = centers.get(l.from);
    const b = centers.get(l.to);
    if (!a || !b) continue;
    let d: string;
    let bend: BendHandle | undefined;
    if (l.shape === "elbow") d = `M${a[0]},${a[1]} H${b[0]} V${b[1]}`;
    else if (l.shape === "vh") {
      const y = l.at ?? (a[1] + b[1]) / 2;
      d = `M${a[0]},${a[1]} V${y} H${b[0]} V${b[1]}`;
      bend = { key: MANUAL_BEND + l.key, x: (a[0] + b[0]) / 2, y, axis: "y", a: 0, b: 0 };
    } else if (l.shape === "hv") {
      const x = l.at ?? (a[0] + b[0]) / 2;
      d = `M${a[0]},${a[1]} H${x} V${b[1]} H${b[0]}`;
      bend = { key: MANUAL_BEND + l.key, x, y: (a[1] + b[1]) / 2, axis: "x", a: 0, b: 0 };
    } else d = `M${a[0]},${a[1]} L${b[0]},${b[1]}`;
    out.push({ key: `l-${l.key}`, d, line: l.key, color: l.color, ...(bend ? { bend } : {}) });
  }
  return out;
}

/** Zobrazení z hotového stromu: každá osoba jednou, na svém místě. */
export function viewFromLayout(layout: Layout, lines: LineStyle = "square", widths?: Map<number, number>): ViewData {
  // v rozložení má každý box svou šířku podle textu, ve stromu Rodina a na šířku jsou všechny stejné:
  // střed boxu zůstane na svém místě, aby čáry mezi partnery byly rovné
  const shift = (person: number, w: number) => (w - (widths?.get(person) ?? w)) / 2;
  const data = emptyView();
  // šikmé spojnice stromu zůstanou i v upraveném rozložení
  data.options.lines = lines;
  const seen = new Set<number>();
  for (const n of layout.nodes) {
    if (seen.has(n.person.id)) continue;
    seen.add(n.person.id);
    const w = n.w ?? layout.boxW ?? DEFAULT_W;
    data.boxes.push({
      key: newKey("b"),
      person: n.person.id,
      x: Math.round(n.x - layout.minX + shift(n.person.id, w)),
      y: Math.round(n.y - layout.minY),
    });
  }
  // rámečky „otec neznámý“ jako komentáře připojené čarou, jde s nimi dál hýbat jako s ostatními
  const boxes = new Map(data.boxes.map((b) => [b.person, b.key]));
  const links: ViewLine[] = [];
  const fathers = new Set<number | undefined>();
  for (const b of layout.blanks ?? []) {
    const to = b.unknown && b.link !== undefined ? boxes.get(b.link) : undefined;
    // osoba je ve stromu víckrát, v rozložení jen jednou
    if (!to || fathers.has(b.father)) continue;
    fathers.add(b.father);
    const c: ViewComment = { key: newKey("c"), text: t().card.fatherUnknown, x: 0, y: 0, color: "#e4e6ea" };
    const size = layoutComment(c);
    c.x = Math.round(b.x - layout.minX + (b.w - size.w) / 2);
    c.y = Math.round(b.y - layout.minY + ((layout.boxH ?? DEFAULT_H) - size.h) / 2);
    data.comments.push(c);
    links.push({ key: newKey("l"), from: c.key, to, shape: "straight", color: "#7a7f87" });
  }
  if (links.length) data.lines = links;
  return data;
}

function overlaps(x: number, y: number, boxes: { x: number; y: number }[]): boolean {
  return boxes.some((b) => Math.abs(b.x - x) < DEFAULT_W + GAP_X / 2 && Math.abs(b.y - y) < DEFAULT_H + GAP_Y / 4);
}

/**
 * Nejbližší volné místo kolem (x, y): zkouší pozice v mřížce o velikosti boxu
 * postupně dál od bodu a vybere tu nejbližší, kde box nic nepřekryje.
 */
export function nearestFreeSpot(x: number, y: number, boxes: { x: number; y: number }[]): [number, number] {
  const [sx, sy] = [snap(x), snap(y)];
  const dx = DEFAULT_W + GAP_X;
  const dy = DEFAULT_H + GAP_Y / 2;
  for (let ring = 0; ring < 60; ring++) {
    let best: [number, number] | null = null;
    let bestD = Infinity;
    for (let i = -ring; i <= ring; i++) {
      for (let j = -ring; j <= ring; j++) {
        if (Math.max(Math.abs(i), Math.abs(j)) !== ring) continue;
        const cx = snap(sx + i * dx);
        const cy = snap(sy + j * dy);
        if (overlaps(cx, cy, boxes)) continue;
        const d = Math.hypot(cx - sx, (cy - sy) * 1.5);
        if (d < bestD) {
          bestD = d;
          best = [cx, cy];
        }
      }
    }
    if (best) return best;
  }
  return [sx, sy];
}

/** Nejbližší volné místo vpravo od (x, y), kam se vejde nový box. */
export function freeSpot(x: number, y: number, boxes: { x: number; y: number }[], dir: 1 | -1 = 1): [number, number] {
  let cx = snap(x);
  for (let i = 0; i < 500 && overlaps(cx, y, boxes); i++) cx += dir * (DEFAULT_W + GAP_X);
  return [cx, snap(y)];
}

export function snap(v: number): number {
  return Math.round(v / GRID) * GRID;
}

const mean = (xs: number[]): number | undefined => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : undefined);

/** Mezera mezi skupinami osob (rodinami) v jedné generaci při novém rozmístění. */
const GAP_UNIT = 2 * GAP_X;
/** Kolikrát může být strom s nataženými dvojicemi širší než s partnery u sebe. */
const MAX_STRETCH = 2;

/**
 * Generace osob zobrazení (0 = nejstarší generace každé souvislé skupiny): rodiče o řádek
 * výš, partneři v řádku, děti níž. `ids` jsou osoby v pořadí, ve kterém se skupiny začínají
 * počítat (při novém rozmístění od osoby nejvýš na ploše).
 */
export function viewGenerations(ids: number[], graph: TreeGraph) {
  const shown = new Set(ids);
  const parentsOf = new Map<number, number[]>();
  const childrenOf = new Map<number, number[]>();
  const partnersOf = new Map<number, number[]>();
  const push = (m: Map<number, number[]>, k: number, v: number) => {
    if (!m.has(k)) m.set(k, []);
    if (!m.get(k)!.includes(v)) m.get(k)!.push(v);
  };
  for (const f of graph.families) {
    const ps = [f.partner1, f.partner2].filter((p): p is number => p !== null && shown.has(p));
    if (ps.length === 2) {
      push(partnersOf, ps[0], ps[1]);
      push(partnersOf, ps[1], ps[0]);
    }
    for (const c of f.children) {
      if (!shown.has(c)) continue;
      for (const p of ps) {
        push(parentsOf, c, p);
        push(childrenOf, p, c);
      }
    }
  }

  // partneři v pořadí svazků jako na kartě osoby
  for (const [p, qs] of partnersOf) {
    if (qs.length < 2) continue;
    const own = inUnionOrder(graph.families.filter((f) => f.partner1 === p || f.partner2 === p), p);
    const rank = (q: number) => own.findIndex((f) => f.partner1 === q || f.partner2 === q);
    qs.sort((a, b) => rank(a) - rank(b));
  }

  // generace: od osoby nejvýš na ploše, rodiče o řádek výš, partneři v řádku, děti níž
  const level = new Map<number, number>();
  const comps: number[][] = [];
  for (const start of ids) {
    if (level.has(start)) continue;
    const comp: number[] = [];
    level.set(start, 0);
    const queue = [start];
    while (queue.length) {
      const id = queue.shift()!;
      comp.push(id);
      const l = level.get(id)!;
      const next: [number[], number][] = [
        [partnersOf.get(id) ?? [], l],
        [parentsOf.get(id) ?? [], l - 1],
        [childrenOf.get(id) ?? [], l + 1],
      ];
      for (const [list, nl] of next) {
        for (const o of list) {
          if (level.has(o)) continue;
          level.set(o, nl);
          queue.push(o);
        }
      }
    }
    const min = Math.min(...comp.map((c) => level.get(c)!));
    for (const c of comp) level.set(c, level.get(c)! - min);
    comps.push(comp);
  }
  return { parentsOf, childrenOf, partnersOf, level, comps };
}

/**
 * Nové rozmístění zobrazení (jako „znovuvytvoření“ pohledu v Ancestry 1): stejné osoby
 * po generacích v řádcích, partneři vedle sebe s místem na popisek svatby, rodiče
 * nad dětmi, nic se nepřekrývá. Pořadí osob v řádku vychází z dosavadního rozmístění,
 * barvy a ručně přidané čáry zůstanou. Komentáře „otec neznámý“ stojí na místě otce,
 * ostatní se posunou s osobou, ke které patří (viewComments.ts).
 */
export function rearrangeView(
  data: ViewData,
  tree: TreeGraph,
  personWidth: (person: number) => number,
  boxH: number,
  unionGap = GAP_X,
): ViewData {
  const boxes = new Map<number, { x: number; y: number }>(data.boxes.map((b) => [b.person, b]));
  const rowH = boxH + GAP_Y;
  const lines = data.lines ?? [];
  const comments: Keyed[] = data.comments.map(layoutComment);
  // komentáře „otec neznámý“ se rozmístí jako osoby se záporným číslem
  const personAt = new Map(data.boxes.map((b) => [b.key, b.person]));
  const unknown = data.comments.flatMap((c, i) => {
    if (c.text.trim().toLowerCase() !== t().card.fatherUnknown.toLowerCase()) return [];
    const person = lines.map((l) => (l.from === c.key ? l.to : l.to === c.key ? l.from : "")).map((k) => personAt.get(k)).find((p) => p !== undefined);
    if (person === undefined) return [];
    return [{ comment: comments[i], person, box: { ...boxes.get(person)!, w: personWidth(person), h: boxH } }];
  });
  const spots = fatherSpots(unknown, tree.families, (p) => boxes.has(p), new Set(tree.father_unknown ?? []));
  const fathers = new Map(spots.map((s, i) => [-1 - i, { ...s, size: comments.find((c) => c.key === s.key)! }]));
  const families = [...tree.families];
  for (const [id, { person, family, size }] of fathers) {
    const by = boxes.get(person)!;
    const right = size.x + size.w / 2 > by.x + personWidth(person) / 2;
    // hned vedle osoby, na které straně byl, aby neměnil pořadí ostatních
    boxes.set(id, family ? { x: by.x + (right ? personWidth(person) + 1 : -size.w - 1), y: by.y } : { x: by.x, y: by.y - rowH });
    // děti vedou dál jen od matky, otec je její partner
    if (family) families.push({ ...family, partner1: family.partner1 ?? id, partner2: family.partner2 ?? id, children: [] });
    else families.push({ id, kind: "partners", partner1: id, partner2: null, position1: 0, position2: 0, children: [person] });
  }
  const graph: TreeGraph = { ...tree, families };
  const width = (id: number) => fathers.get(id)?.size.w ?? personWidth(id);
  if (boxes.size < 2) return data;
  const ids = [...boxes.keys()];
  const { partnersOf, level, comps } = viewGenerations(
    [...ids].sort((a, b) => boxes.get(a)!.y - boxes.get(b)!.y || boxes.get(a)!.x - boxes.get(b)!.x),
    graph,
  );

  const cx = (id: number) => boxes.get(id)!.x + width(id) / 2;
  /**
   * Pořadí partnerů v řádku. Osoba s více partnery (a partneři jen její) jako ve stromu:
   * 1. partner vlevo, 2. vpravo a další za ním; jinak dosavadní pořadí zleva.
   */
  const orderUnit = (unit: number[]): number[] => {
    const byX = [...unit].sort((a, b) => cx(a) - cx(b));
    const inUnit = (p: number) => unit.includes(p);
    const hub = byX.find((p) => (partnersOf.get(p) ?? []).filter(inUnit).length >= 2);
    if (hub === undefined) return byX;
    const ps = (partnersOf.get(hub) ?? []).filter(inUnit);
    const star = ps.length === unit.length - 1 && ps.every((p) => (partnersOf.get(p) ?? []).filter(inUnit).every((q) => q === hub));
    if (!star) return byX;
    return [ps[0], hub, ...ps.slice(1)];
  };
  const pos = new Map<number, number>();
  let offset = 0;
  // samostatné skupiny osob (bez vazby mezi sebou) vedle sebe v dosavadním pořadí
  comps.sort((a, b) => Math.min(...a.map((i) => boxes.get(i)!.x)) - Math.min(...b.map((i) => boxes.get(i)!.x)));
  for (const comp of comps) {
    const inComp = new Set(comp);
    const shownFamilies = graph.families
      .map((f) => ({
        parents: [f.partner1, f.partner2].filter((p): p is number => p !== null && inComp.has(p)),
        kids: f.children.filter((c) => inComp.has(c)),
      }))
      .filter((f) => f.parents.length && f.kids.length);
    // tvoří vazby smyčku (křížové sňatky mezi rody)? osoby a svazky jako body: bez smyčky je vazeb o jednu méně než bodů
    const ties = graph.families.map((f) => [f.partner1, f.partner2, ...f.children].filter((p) => p !== null && inComp.has(p)).length).filter((n) => n > 0);
    const loops = ties.reduce((a, b) => a + b, 0) >= comp.length + ties.length;
    const familiesOf = new Map<number, typeof shownFamilies>();
    for (const f of shownFamilies) for (const c of f.kids) familiesOf.set(c, [...(familiesOf.get(c) ?? []), f]);
    const maxL = Math.max(...comp.map((c) => level.get(c)!));
    // řádky ze skupin partnerů (osoba s více partnery je spojí do jedné skupiny)
    const startRows: number[][][] = [];
    for (let l = 0; l <= maxL; l++) {
      const inRow = comp.filter((c) => level.get(c) === l).sort((a, b) => cx(a) - cx(b));
      const units: number[][] = [];
      const unitOf = new Map<number, number[]>();
      for (const id of inRow) {
        if (unitOf.has(id)) continue;
        const unit: number[] = [];
        const stack = [id];
        while (stack.length) {
          const p = stack.pop()!;
          if (unitOf.has(p) || level.get(p) !== l) continue;
          unitOf.set(p, unit);
          unit.push(p);
          stack.push(...(partnersOf.get(p) ?? []));
        }
        units.push(orderUnit(unit));
      }
      startRows.push(units);
    }
    let rows = startRows;
    /** Smí se dvojice natáhnout, aby každý stál pod svými rodiči, a natáhla se některá? */
    let stretch = true;
    let stretched = false;
    const gapU = Math.max(GAP_X, unionGap);
    const unitW = (u: number[]) => u.reduce((sum, id) => sum + width(id), 0) + (u.length - 1) * gapU;
    /** Odsazení členů skupiny partnerů natěsno (s místem na popisek svatby). */
    const tight = (u: number[]) => {
      const offs: number[] = [];
      let x = 0;
      for (const id of u) {
        offs.push(x);
        x += width(id) + gapU;
      }
      return offs;
    };
    const place = (u: number[], left: number, offs = tight(u)) => u.forEach((id, i) => pos.set(id, left + offs[i]));
    const center = (u: number[]) => (pos.get(u[0])! + pos.get(u[u.length - 1])! + width(u[u.length - 1])) / 2;
    /**
     * Odkud vede čára k dětem (stejně jako ve viewLayout): ze středu mezery mezi partnery,
     * od jednoho rodiče ze středu jeho boxu, od vzdáleného partnera z mezery hned vedle něj.
     */
    const lineStart = (parents: number[], x: (id: number) => number, row: number[]): number => {
      if (parents.length < 2) return x(parents[0]) + width(parents[0]) / 2;
      const [a, b] = x(parents[0]) <= x(parents[1]) ? parents : [parents[1], parents[0]];
      const [ia, ib] = [row.indexOf(a), row.indexOf(b)];
      if (ia >= 0 && ib >= 0 && row.slice(ia + 1, ib).some((id) => id > 0)) {
        const count = (p: number) => (partnersOf.get(p) ?? []).filter((q) => q > 0).length;
        return count(b) > count(a) ? x(a) + width(a) + farGap(x(row[ia + 1]) - x(a) - width(a)) : x(b) - farGap(x(b) - x(row[ib - 1]) - width(row[ib - 1]));
      }
      return (x(a) + width(a) + x(b)) / 2;
    };
    const unitWith = (id: number) => rows[level.get(id)!].find((u) => u.includes(id)) ?? [id];
    // několikrát dolů a nahoru: děti pod rodiče, rodiče nad děti (bez překrytí, pořadí podle cíle)
    /** Místo pod čarou od vlastních rodičů osoby (jen rodičů na ploše), jinak undefined. */
    const ownParents = (id: number): number | undefined =>
      mean((familiesOf.get(id) ?? []).map((f) => lineStart(f.parents, (p) => pos.get(p)!, unitWith(f.parents[0]))));
    /** Kde má skupina s danými odstupy začínat, aby čára k dětem vedla přesně nad ně. */
    const overChildren = (u: number[], offs: number[]): number | undefined => {
      const at = (id: number) => offs[u.indexOf(id)];
      const lefts: number[] = [];
      for (const f of shownFamilies) {
        const parents = f.parents.filter((p) => u.includes(p));
        if (!parents.length) continue;
        const start = lineStart(parents, at, u);
        for (const c of f.kids) lefts.push(pos.get(c)! + width(c) / 2 - start);
      }
      return mean(lefts);
    };
    /**
     * Rozložení skupiny partnerů pod rodiči (jako vývod v Ancestry 1): každý, kdo má na ploše
     * rodiče, stojí pod svými rodiči a čára svazku se natáhne. Partner bez rodičů zůstane
     * u svého partnera; osoba s více partnery drží pořadí a celá skupina se posune pod její rodiče.
     * Vrací pořadí, odsazení členů a kde má skupina začínat.
     */
    const underParents = (u: number[]): { u: number[]; offs: number[]; left: number } | undefined => {
      const t = u.map(ownParents);
      if (t.every((x) => x === undefined)) return undefined;
      if (stretch && u.length === 2 && t[0] !== undefined && t[1] !== undefined) {
        // dvojice, kde oba mají rodiče: každý pod svými, pořadí podle rodičů
        const [a, b] = t[0] <= t[1] ? [0, 1] : [1, 0];
        const pair = [u[a], u[b]];
        const la = t[a]! - width(pair[0]) / 2;
        const lb = t[b]! - width(pair[1]) / 2;
        const min = width(pair[0]) + gapU;
        if (lb - la >= min) {
          stretched = true;
          return { u: pair, offs: [0, lb - la], left: la };
        }
        // rodiče příliš blízko: natěsno, uprostřed mezi oběma místy
        return { u: pair, offs: [0, min], left: (la + lb - min) / 2 };
      }
      // jinak natěsno; skupina se posune pod rodiče osoby s více partnery, nebo toho, kdo rodiče má
      const offs = tight(u);
      const hub = u.find((p) => (partnersOf.get(p) ?? []).filter((q) => u.includes(q)).length >= 2);
      const anchors = (hub !== undefined && t[u.indexOf(hub)] !== undefined ? [u.indexOf(hub)] : u.map((_, i) => i)).filter(
        (i) => t[i] !== undefined,
      );
      const left = anchors.reduce((sum, i) => sum + t[i]! - width(u[i]) / 2 - offs[i], 0) / anchors.length;
      return { u, offs, left };
    };
    const settle = (units: number[][], down: boolean) => {
      // směrem dolů: každý pod svými rodiči; nahoru: skupina drží dosavadní rozestupy a posune se nad děti
      const want = units.map((u) => {
        const below = down ? underParents(u) : undefined;
        if (below) return { u: below.u, offs: below.offs, w: below.offs[below.offs.length - 1] + width(below.u[below.u.length - 1]), c: 0, left: below.left };
        const offs = u.map((id) => pos.get(id)! - pos.get(u[0])!);
        const w = offs[offs.length - 1] + width(u[u.length - 1]);
        return { u, offs, w, c: center(u), left: down ? undefined : overChildren(u, offs) };
      });
      for (const w of want) if (w.left !== undefined) w.c = w.left + w.w / 2;
      want.sort((a, b) => a.c - b.c);
      // nejbližší rozmístění v daném pořadí bez překrytí (izotonická regrese)
      const blocks: { start: number; n: number; sum: number }[] = [];
      let off = 0;
      const offs: number[] = [];
      want.forEach((w, i) => {
        offs.push(off);
        let b = { start: i, n: 1, sum: w.c - w.w / 2 - off };
        while (blocks.length && blocks[blocks.length - 1].sum / blocks[blocks.length - 1].n >= b.sum / b.n) {
          const p = blocks.pop()!;
          b = { start: p.start, n: p.n + b.n, sum: p.sum + b.sum };
        }
        blocks.push(b);
        off += w.w + GAP_UNIT;
      });
      for (const b of blocks) {
        const base = b.sum / b.n;
        for (let i = b.start; i < b.start + b.n; i++) place(want[i].u, base + offs[i], want[i].offs);
      }
      units.splice(0, units.length, ...want.map((w) => w.u));
    };
    /** Rozmístí celou skupinu od začátku a vrátí její levý a pravý okraj. */
    const arrange = (): [number, number] => {
      rows = startRows.map((units) => [...units]);
      // výchozí: řádky natěsno v dosavadním pořadí
      for (const units of rows) {
        let x = 0;
        for (const u of units) {
          place(u, x);
          x += unitW(u) + GAP_UNIT;
        }
      }
      for (let pass = 0; pass < 4; pass++) {
        for (let l = 1; l <= maxL; l++) settle(rows[l], true);
        for (let l = maxL - 1; l >= 0; l--) settle(rows[l], false);
      }
      let [left, right] = [Infinity, -Infinity];
      for (const c of comp) {
        left = Math.min(left, pos.get(c)!);
        right = Math.max(right, pos.get(c)! + width(c));
      }
      return [left, right];
    };
    let [minX, maxX] = arrange();
    if (loops && stretched) {
      // Křížové sňatky mezi rody: natažené dvojice od sebe odtlačují ostatní, ti zase svoje rodiče a strom
      // by rostl donekonečna. Je-li výrazně širší než s partnery u sebe, zůstanou partneři u sebe.
      const free = new Map(pos);
      stretch = false;
      const [l, r] = arrange();
      if (maxX - minX > MAX_STRETCH * (r - l)) [minX, maxX] = [l, r];
      else for (const c of comp) pos.set(c, free.get(c)!);
    }
    for (const c of comp) pos.set(c, pos.get(c)! - minX + offset);
    offset += maxX - minX + 3 * GAP_UNIT;
  }

  // plocha zůstane, kde byla (levý horní roh boxů osob); od mřížky, aby se opakováním nic nehýbalo
  const people = data.boxes.map((b) => b.person);
  const x0 = snap(Math.min(...data.boxes.map((b) => b.x))) - Math.min(...people.map((p) => pos.get(p)!));
  const y0 = snap(Math.min(...data.boxes.map((b) => b.y))) - Math.min(...people.map((p) => level.get(p)!)) * rowH;
  // vodorovně bez mřížky, aby dítě stálo přesně pod čarou
  const placed = (id: number): Rect => ({ x: Math.round((x0 + pos.get(id)!) * 100) / 100, y: snap(y0 + level.get(id)! * rowH), w: width(id), h: boxH });

  const before = new Map<string, Rect>(data.boxes.map((b) => [b.key, { x: b.x, y: b.y, w: width(b.person), h: boxH }]));
  const after = new Map<string, Rect>(data.boxes.map((b) => [b.key, placed(b.person)]));
  const moved = new Map<string, { x: number; y: number }>();
  const labels: Rect[] = [];
  for (const [id, { key, size }] of fathers) {
    const at = placed(id);
    const spot = { x: Math.round(at.x), y: Math.round(at.y + (boxH - size.h) / 2), w: size.w, h: size.h };
    moved.set(key, spot);
    before.set(key, size);
    after.set(key, spot);
  }
  // popisek svatby mezi partnery vedle sebe
  if (unionGap > GAP_X) {
    for (const f of tree.families) {
      if (f.partner1 === null || f.partner2 === null || !boxes.has(f.partner1) || !boxes.has(f.partner2)) continue;
      const [a, b] = [placed(f.partner1), placed(f.partner2)].sort((p, q) => p.x - q.x);
      if (a.y !== b.y || b.x <= a.x + a.w) continue;
      const w = Math.min(unionGap, b.x - a.x - a.w);
      labels.push({ x: (a.x + a.w + b.x - w) / 2, y: a.y, w, h: boxH });
    }
  }
  const rest = comments.filter((c) => !moved.has(c.key));
  for (const [key, spot] of moveComments(rest, before, after, lines, labels, new Set(moved.keys()))) moved.set(key, spot);
  // zlomy čar spočítané pro staré rozmístění by nové zkřivily
  const { bends: _, ...kept } = data;
  return {
    ...kept,
    boxes: data.boxes.map((b) => {
      const { x, y } = after.get(b.key)!;
      return { ...b, x, y };
    }),
    comments: data.comments.map((c) => {
      const spot = moved.get(c.key);
      return spot ? { ...c, x: spot.x, y: spot.y } : c;
    }),
    ...(data.lines ? { lines: data.lines.map(({ at: _at, ...l }) => l) } : {}),
  };
}
