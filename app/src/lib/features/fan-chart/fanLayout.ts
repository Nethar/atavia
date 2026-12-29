// Rozvržení vějířového grafu: výseče mezikruží podle Kekuleho čísel a texty v nich.
// Stejné rozvržení kreslí okno (FanChart.svelte) i tisk a export (fanSvg.ts).
import { years } from "$lib/treeLayout";
import type { PersonRef } from "$lib/types";

export interface FanSlot {
  number: number;
  person: PersonRef;
  given: string;
  surname: string;
  country: string | null;
  has_parents: boolean;
  /** Osoba má zapsáno „otec neznámý“. */
  father_unknown?: boolean;
}

export interface FanChartData {
  root: number;
  generations: number;
  /** Kolik generací předků je zapsaných (nejvýš 15). */
  total: number;
  slots: FanSlot[];
}

/** Rozpětí vějíře ve stupních. */
export type FanSpan = 180 | 270 | 360;
export type FanColors = "line" | "country" | "none";

export interface FanLine {
  text: string;
  bold: boolean;
  size: number;
  /** Svislá poloha účaří v pootočené soustavě výseče. */
  y: number;
}

export interface FanSegment {
  key: string;
  number: number;
  generation: number;
  slot: FanSlot | null;
  d: string;
  fill: string;
  /** Střed textu a jeho pootočení (ve stupních). */
  x: number;
  y: number;
  angle: number;
  lines: FanLine[];
  /** Šířka bílého okraje: u úzkých výsečí vnějších generací tenčí, aby výseč nezmizela. */
  stroke: number;
  /** Poloměry a úhly výseče (pro rozměry grafu). */
  r1: number;
  r2: number;
  a1: number;
  a2: number;
  /** Barva textu (jinak tmavá). */
  ink?: string;
  /** Prázdné místo (volba Pokrytí): komu chybí rodič, který, a jestli ho má smysl hledat. */
  gap?: {
    child: FanSlot;
    father: boolean;
    /** „Otec neznámý“ a místa nad ním. */
    closed: boolean;
    /** Chybí přímo rodič známé osoby (ne až jeho předek). */
    direct: boolean;
  };
}

export interface FanLegendItem {
  label: string;
  color: string;
  /** Druhá polovina vzorku (matčina strana). */
  second?: string;
}

export interface FanLayout {
  segments: FanSegment[];
  minX: number;
  minY: number;
  width: number;
  height: number;
  /** Barvy zemí (jen u barev podle země narození). */
  legend: FanLegendItem[];
  /** Silné mezery mezi čtvrtinami (volba Pokrytí). */
  rays?: { x1: number; y1: number; x2: number; y2: number }[];
  /** Popisky mimo výseče: příjmení na obvodu a čísla generací. */
  marks?: { x: number; y: number; angle: number; text: string; size: number; bold: boolean }[];
  /** Vzor výplně, na který výseče odkazují. */
  pattern?: string;
}

/** Výplň výseče bez osoby (neznámý předek). */
const EMPTY = "#f6f6f7";

/** Poloměr kruhu s osobou uprostřed. */
export const CENTER_R = 72;

/** Šířka vnitřních mezikruží s textem napříč výsečí. */
const ARC_RING = 84;
/** Nejmenší šířka mezikruží s textem podél poloměru. */
const RADIAL_RING = 124;
/** Nejvíc, o kolik se mezikruží s textem podél poloměru prodlouží, aby se vešla jména. */
const MAX_RING = 300;

const rad = (deg: number) => (deg * Math.PI) / 180;
export const pt = (r: number, deg: number): [number, number] => [r * Math.cos(rad(deg)), r * Math.sin(rad(deg))];
const f = (n: number) => Math.round(n * 100) / 100;

/** Obrys výseče mezikruží (úhly ve stupních, 0 = vpravo, po směru hodin). */
export function sector(r1: number, r2: number, a1: number, a2: number): string {
  if (a2 - a1 >= 359.99) {
    // celé mezikruží (nebo kruh) dvěma půlkruhy
    const ring = (r: number, sweep: 0 | 1) =>
      `M ${f(r)} 0 A ${f(r)} ${f(r)} 0 1 ${sweep} ${f(-r)} 0 A ${f(r)} ${f(r)} 0 1 ${sweep} ${f(r)} 0 Z`;
    return r1 > 0 ? `${ring(r2, 1)} ${ring(r1, 0)}` : ring(r2, 1);
  }
  const large = a2 - a1 > 180 ? 1 : 0;
  const [x1, y1] = pt(r2, a1);
  const [x2, y2] = pt(r2, a2);
  if (r1 <= 0) return `M 0 0 L ${f(x1)} ${f(y1)} A ${f(r2)} ${f(r2)} 0 ${large} 1 ${f(x2)} ${f(y2)} Z`;
  const [x3, y3] = pt(r1, a2);
  const [x4, y4] = pt(r1, a1);
  return `M ${f(x1)} ${f(y1)} A ${f(r2)} ${f(r2)} 0 ${large} 1 ${f(x2)} ${f(y2)} L ${f(x3)} ${f(y3)} A ${f(r1)} ${f(r1)} 0 ${large} 0 ${f(x4)} ${f(y4)} Z`;
}

/** Přibližná šířka textu v písmu Noto Sans. */
const textWidth = (s: string, size: number, bold: boolean) => s.length * size * (bold ? 0.6 : 0.56);

function cut(s: string, size: number, bold: boolean, max: number): string {
  if (textWidth(s, size, bold) <= max) return s;
  const n = Math.max(1, Math.floor(max / (size * (bold ? 0.6 : 0.56))) - 1);
  return s.length > n ? s.slice(0, n) + "…" : s;
}

/**
 * Řádky textu do obdélníku `length` × `height` (délka řádku × výška pro řádky):
 * jméno, příjmení a roky, když se vejdou, jinak méně řádků menším písmem.
 */
export function fitLines(slot: FanSlot, length: number, height: number, maxSize: number): FanLine[] {
  const given = slot.given || (slot.surname ? "" : slot.person.name);
  const surname = slot.surname;
  const life = years(slot.person);
  const full = [given, surname].filter(Boolean).join(" ");
  const variants: { text: string; bold: boolean; scale: number }[][] = [
    [
      { text: given, bold: false, scale: 1 },
      { text: surname, bold: true, scale: 1 },
      { text: life, bold: false, scale: 0.85 },
    ].filter((l) => l.text),
    [
      { text: full, bold: true, scale: 1 },
      { text: life, bold: false, scale: 0.85 },
    ].filter((l) => l.text),
    // vnější generace: jméno a roky na jednom řádku podél poloměru
    [{ text: [full, life].filter(Boolean).join(" "), bold: true, scale: 1 }].filter((l) => l.text),
    [{ text: full, bold: true, scale: 1 }].filter((l) => l.text),
  ];
  for (const [i, lines] of variants.entries()) {
    if (!lines.length) continue;
    const byHeight = height / lines.reduce((s, l) => s + l.scale * 1.22, 0);
    const byLength = Math.min(...lines.map((l) => length / (textWidth(l.text, 1, l.bold) * l.scale || 1)));
    const size = Math.min(maxSize, byHeight, byLength);
    const min = [8, 7, 4][i] ?? 0;
    if (size >= min) return place(lines, Math.max(size, Math.min(4, byHeight)), length);
  }
  return [];
}

function place(lines: { text: string; bold: boolean; scale: number }[], size: number, length: number): FanLine[] {
  const heights = lines.map((l) => l.scale * size * 1.22);
  const total = heights.reduce((a, b) => a + b, 0);
  let y = -total / 2;
  return lines.map((l, i) => {
    const s = f(l.scale * size);
    const line = { text: cut(l.text, s, l.bold, length), bold: l.bold, size: s, y: f(y + heights[i] / 2 + s * 0.35) };
    y += heights[i];
    return line;
  });
}

/** Světlé barvy zemí (tmavý text na nich zůstane čitelný). */
const COUNTRY_COLORS = [
  "#bcd4f6", "#f6c9b9", "#c8e6c0", "#f3e2a4", "#dcc8ef", "#b9e4e0",
  "#f4c4da", "#d9dcb0", "#c9d0db", "#f0d0a8", "#c4dcef", "#e2c4c4",
];
const UNKNOWN = "#e9eaec";
/** Výseč otce, který je zapsaný jako neznámý. */
const NO_FATHER = "#dfe2e6";

/** Zástupná výseč jen s textem („otec neznámý“). */
function unknownSlot(text: string): FanSlot {
  const person: PersonRef = { id: 0, name: text, sex: "Male", birth: null, death: null, living: false, portrait: null };
  return { number: 0, person, given: text, surname: "", country: null, has_parents: false };
}

function generationOf(n: number): number {
  return Math.floor(Math.log2(n));
}

/** Osoba uprostřed vějíře. */
export function rootSegment(root: FanSlot, span: FanSpan, fill: string): FanSegment {
  const start = -90 - span / 2;
  const full = span === 360;
  const [x, y] = full ? [0, 0] : pt(CENTER_R * (span === 180 ? 0.48 : 0.25), -90);
  return {
    key: "1",
    number: 1,
    generation: 0,
    slot: root,
    d: sector(0, CENTER_R, start, start + span),
    fill,
    x: f(x),
    y: f(y),
    angle: 0,
    lines: fitLines(root, CENTER_R * (full ? 1.7 : 1.5), CENTER_R * (full ? 1.2 : 0.8), 15),
    stroke: 1.5,
    r1: 0,
    r2: CENTER_R,
    a1: start,
    a2: start + span,
  };
}

export function fanLayout(
  data: FanChartData,
  opt: { span: FanSpan; colors: FanColors; unknownCountry: string; paternal: string; maternal: string; fatherUnknown: string; blanks?: boolean },
): FanLayout {
  const span = opt.span;
  const start = -90 - span / 2;
  const slots = new Map(data.slots.map((s) => [s.number, s]));
  const G = data.generations;

  // barvy zemí podle četnosti
  const countries = new Map<string, number>();
  for (const s of data.slots) if (s.country) countries.set(s.country, (countries.get(s.country) ?? 0) + 1);
  const order = [...countries.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map((e) => e[0]);
  const countryColor = new Map(order.map((c, i) => [c, COUNTRY_COLORS[i % COUNTRY_COLORS.length]]));

  function fill(n: number, slot: FanSlot | null): string {
    if (!slot) return EMPTY;
    if (opt.colors === "none") return n === 1 ? "#fff4cc" : "#ffffff";
    if (opt.colors === "country") return slot.country ? countryColor.get(slot.country)! : UNKNOWN;
    if (n === 1) return "#fff4cc";
    const g = generationOf(n);
    const paternal = n >> (g - 1) === 2;
    // vnitřní generace sytější, vnější světlejší; od 10. generace už stejně (aby tenké paprsky nezbledly)
    const light = 70 + (Math.min(g, 10) - 1) * (18 / Math.max(1, Math.min(G, 10) - 1));
    return paternal ? `hsl(212 62% ${light}%)` : `hsl(342 58% ${light}%)`;
  }

  const segments: FanSegment[] = [];
  // osoba uprostřed
  const root = slots.get(1);
  if (root) segments.push(rootSegment(root, span, fill(1, root)));
  // Kreslí se jen známí předkové; mezikruží končí generací, ve které už nikdo není.
  // S volbou „Místo i pro neznámé předky“ jsou všechny výseče až do zvolené generace
  // (prázdné na vpisování rukou).
  let r1 = CENTER_R;
  for (let g = 1; g <= G; g++) {
    const count = 2 ** g;
    const step = span / count;
    const known: [number, FanSlot][] = [];
    const empty: number[] = [];
    // otec zapsaný jako neznámý: výseč s textem i bez volby prázdných míst
    const unknown = new Set<number>();
    for (let i = 0; i < count; i++) {
      const slot = slots.get(count + i);
      if (slot) known.push([i, slot]);
      else if (i % 2 === 0 && slots.get((count + i) / 2)?.father_unknown) unknown.add(i);
      else if (opt.blanks) empty.push(i);
    }
    if (!known.length && !empty.length && !unknown.size) break;
    // text napříč výsečí, dokud je oblouk dost dlouhý; pak podél poloměru
    const radial = g > 3 && rad(step) * (r1 + RADIAL_RING / 2) < RADIAL_RING * 1.05;
    let w = g <= 3 ? ARC_RING : RADIAL_RING;
    if (radial) {
      // mezikruží se prodlouží, aby se jméno s roky vešlo na řádek písmem, jaké dovolí šířka výseče
      const size = Math.min(13, (rad(step) * (r1 + w * 0.3) * 0.88) / 1.22);
      for (const [, slot] of known) {
        const given = slot.given || (slot.surname ? "" : slot.person.name);
        const text = [given, slot.surname, years(slot.person)].filter(Boolean).join(" ");
        w = Math.max(w, Math.min(MAX_RING, textWidth(text, size, true) + 12));
      }
    }
    const r2 = r1 + w;
    const rm = r1 + w / 2;
    const texts: [number, FanSlot | null, FanSlot][] = known.map(([i, slot]) => [i, slot, slot]);
    for (const i of unknown) texts.push([i, null, unknownSlot(opt.fatherUnknown)]);
    for (const [i, slot, text] of texts) {
      const n = count + i;
      const a1 = start + i * step;
      const a2 = a1 + step;
      const mid = (a1 + a2) / 2;
      const arc = rad(step) * rm;
      const norm = ((mid % 360) + 360) % 360;
      let angle: number;
      let lines: FanLine[];
      if (!radial) {
        // text napříč výsečí (podél oblouku); dole otočený, aby nebyl vzhůru nohama
        angle = norm > 0 && norm < 180 ? mid - 90 : mid + 90;
        lines = fitLines(text, Math.min(arc, rad(step) * r1 + 20) * 0.9, w * 0.82, 14);
      } else {
        // text podél poloměru; vlevo otočený o 180°, aby se četl zleva doprava
        angle = norm > 90 && norm < 270 ? mid + 180 : mid;
        lines = fitLines(text, w - 10, rad(step) * (r1 + w * 0.3) * 0.88, 13);
      }
      const [x, y] = pt(rm, mid);
      segments.push({
        key: String(n),
        number: n,
        generation: g,
        slot,
        d: sector(r1, r2, a1, a2),
        fill: slot ? fill(n, slot) : NO_FATHER,
        x: f(x),
        y: f(y),
        angle: f(angle),
        lines: slot ? lines : lines.map((l) => ({ ...l, bold: false })),
        stroke: f(Math.min(1.5, rad(step) * r1 * 0.15)),
        r1,
        r2,
        a1,
        a2,
      });
    }
    for (const i of empty) {
      const a1 = start + i * step;
      const a2 = a1 + step;
      segments.push({
        key: String(count + i),
        number: count + i,
        generation: g,
        slot: null,
        d: sector(r1, r2, a1, a2),
        fill: EMPTY,
        x: 0,
        y: 0,
        angle: 0,
        lines: [],
        stroke: f(Math.min(1.5, rad(step) * r1 * 0.15)),
        r1,
        r2,
        a1,
        a2,
      });
    }
    r1 = r2;
  }

  // rozměry: osoba uprostřed a rohy a krajní body výsečí
  const points: [number, number][] = [[0, 0]];
  for (const s of segments) {
    points.push(pt(s.r2, s.a1), pt(s.r2, s.a2), pt(s.r1, s.a1), pt(s.r1, s.a2));
    for (let a = -360; a <= 360; a += 90) if (a > s.a1 && a < s.a2) points.push(pt(s.r2, a));
  }
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const minX = Math.min(...xs);
  const minY = Math.min(...ys);
  const legend: FanLegendItem[] =
    opt.colors === "country"
      ? [
          ...order.map((c) => ({ label: c, color: countryColor.get(c)! })),
          ...(data.slots.some((s) => !s.country) ? [{ label: opt.unknownCountry, color: UNKNOWN }] : []),
        ]
      : opt.colors === "line" && data.slots.length > 1
        ? [
            { label: opt.paternal, color: "hsl(212 62% 76%)" },
            { label: opt.maternal, color: "hsl(342 58% 76%)" },
          ]
        : [];
  return {
    segments,
    minX: f(minX),
    minY: f(minY),
    width: f(Math.max(...xs) - minX),
    height: f(Math.max(...ys) - minY),
    legend,
  };
}
