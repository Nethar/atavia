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
  /** Neznámý předek; v okně se výplň přizpůsobí podkladu (`fill` platí pro tisk). */
  tint?: "father" | "mother" | "gray";
  /** Prázdné místo: komu chybí rodič, který, a jestli ho má smysl hledat. */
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
  /** Neznámí předci: v okně podle podkladu. */
  tint?: "line" | "gray";
}

export interface FanLayout {
  segments: FanSegment[];
  minX: number;
  minY: number;
  width: number;
  height: number;
  /** Barvy zemí (jen u barev podle země narození). */
  legend: FanLegendItem[];
  /** Silné mezery mezi čtvrtinami. */
  rays: { x1: number; y1: number; x2: number; y2: number }[];
  /** Popisky mimo výseče: příjmení na obvodu a čísla generací. */
  marks: { x: number; y: number; angle: number; text: string; size: number; bold: boolean }[];
  /** Šrafy, na které výseče nad neznámým otcem odkazují. */
  pattern?: string;
  /** Barva okrajů výsečí, když nemají splynout s podkladem (bez barev). */
  edge?: string;
}

/** Poloměr kruhu s osobou uprostřed. */
export const CENTER_R = 72;

/** Do které generace je text napříč výsečí; dál podél poloměru. */
const ACROSS = 3;
/**
 * Šířka mezikruží. Nezávisí na jménech, aby se vějíř přepnutím voleb nepohnul. Ve vnějších
 * generacích omezuje písmo šířka výseče, delší mezikruží by jména nezvětšilo.
 */
const ringWidth = (g: number) => (g <= ACROSS ? 68 : g <= 6 ? 88 : g <= 8 ? 120 : 80);
/** Od které generace se sousední prázdná místa nad stejným předkem kreslí jako jedno. */
const MERGE_FROM = 9;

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
  // zaokrouhlené písmo smí být o zlomek širší, než vyšlo
  if (textWidth(s, size, bold) <= max * 1.01) return s;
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
/** Známý předek bez země narození. */
const NO_COUNTRY = "#cdd0d5";
/** Otcova a matčina strana: známí předci a prázdná místa. */
const KNOWN = ["#336fc9", "#c04a76"];
const UNKNOWN = ["#dbe7f8", "#f8dfe7"];
/** Prázdná místa, když barvy neznamenají linii. */
const UNKNOWN_GRAY = "#f0f1f3";
/** Šrafy míst, kam se dál nejde dostat; vzor s tímto id je v okně i v tisku. */
export const CLOSED_ID = "fan-closed";
const CLOSED = `url(#${CLOSED_ID})`;
const CLOSED_PATTERN =
  `<pattern id="${CLOSED_ID}" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">` +
  `<rect width="7" height="7" fill="#e4e6ea"/><rect class="stripe" width="2.6" height="7" fill="#c3c8cf"/></pattern>`;

/** Zástupná výseč jen s textem („otec neznámý“). */
function unknownSlot(text: string): FanSlot {
  const person: PersonRef = { id: 0, name: text, sex: "Male", birth: null, death: null, living: false, portrait: null };
  return { number: 0, person, given: text, surname: "", country: null, has_parents: false };
}

const generationOf = (n: number) => Math.floor(Math.log2(n));
/** Čitelně natočený text napříč výsečí a podél poloměru (úhel středu výseče). */
function upright(mid: number, across: boolean): number {
  const norm = ((mid % 360) + 360) % 360;
  if (across) return norm > 0 && norm < 180 ? mid - 90 : mid + 90;
  return norm > 90 && norm < 270 ? mid + 180 : mid;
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

export interface FanOptions {
  span: FanSpan;
  colors: FanColors;
  /** Volba Pokrytí: prázdná místa a legenda, co je známé a co ne. Známí předci se nepohnou. */
  coverage?: boolean;
  /** Prázdná místa i bez pokrytí (na vpisování rukou). */
  blanks?: boolean;
  labels: { unknownCountry: string; paternal: string; maternal: string; fatherUnknown: string; known: string; unknown: string; closed: string };
}

export function fanLayout(data: FanChartData, opt: FanOptions): FanLayout {
  const { span, colors, labels } = opt;
  const start = -90 - span / 2;
  const slots = new Map(data.slots.map((s) => [s.number, s]));
  // mezikruží končí generací, ve které už nikdo není; prázdná místa jdou až do zvolené
  const last = Math.max(0, ...data.slots.map((s) => generationOf(s.father_unknown ? s.number * 2 : s.number)));
  const G = opt.coverage || opt.blanks ? data.generations : Math.min(data.generations, last);
  const inner = [0, CENTER_R];
  for (let g = 1; g <= G; g++) inner.push(inner[g] + ringWidth(g));
  const R = inner[G + 1];

  // barvy zemí podle četnosti
  const countries = new Map<string, number>();
  const drawn = data.slots.filter((s) => generationOf(s.number) <= G);
  for (const s of drawn) if (s.country) countries.set(s.country, (countries.get(s.country) ?? 0) + 1);
  const order = [...countries.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map((e) => e[0]);
  const countryColor = new Map(order.map((c, i) => [c, COUNTRY_COLORS[i % COUNTRY_COLORS.length]]));
  /** 0 = otcova strana, 1 = matčina. */
  const side = (g: number, i: number) => (i < 2 ** (g - 1) ? 0 : 1);

  function fill(slot: FanSlot, g: number, i: number): string {
    if (colors === "country") return slot.country ? countryColor.get(slot.country)! : NO_COUNTRY;
    if (g === 0) return "#fff4cc";
    return colors === "none" ? "#ffffff" : KNOWN[side(g, i)];
  }

  const segments: FanSegment[] = [];
  const root = slots.get(1);
  if (root) segments.push(rootSegment(root, span, fill(root, 0, 0)));

  /** Místa `from`–`to` (bez posledního) jedné generace, s textem osoby nebo zástupným. */
  function cell(g: number, from: number, to: number, look: Pick<FanSegment, "fill" | "ink" | "tint" | "gap">, text?: FanSlot) {
    const step = span / 2 ** g;
    const a1 = start + from * step;
    const a2 = start + to * step;
    const mid = (a1 + a2) / 2;
    const r1 = inner[g];
    const w = ringWidth(g);
    const across = g <= ACROSS;
    const [x, y] = pt(r1 + w / 2, mid);
    const lines = !text
      ? []
      : across
        ? fitLines(text, Math.min(rad(step) * (r1 + w / 2), rad(step) * r1 + 20) * 0.9, w * 0.86, 14)
        : fitLines(text, w - 8, rad(step) * (r1 + w * 0.3) * 0.88, 12.5);
    segments.push({
      key: String(2 ** g + from),
      number: 2 ** g + from,
      generation: g,
      slot: text && !look.gap ? text : null,
      d: sector(r1, r1 + w, a1, a2),
      x: f(x),
      y: f(y),
      angle: f(upright(mid, across)),
      lines,
      stroke: f(Math.min(1.5, rad(step) * r1 * 0.15)),
      r1,
      r2: r1 + w,
      a1,
      a2,
      ...look,
    });
  }

  for (const slot of drawn) {
    if (slot.number === 1) continue;
    const g = generationOf(slot.number);
    const i = slot.number - 2 ** g;
    cell(g, i, i + 1, { fill: fill(slot, g, i), ink: colors === "line" ? "#ffffff" : undefined }, slot);
  }
  // prázdná místa: každé začíná u chybějícího rodiče známé osoby a pokračuje až k okraji
  for (const child of drawn) {
    for (const hole of [child.number * 2, child.number * 2 + 1]) {
      const first = generationOf(hole);
      if (first > G || slots.has(hole)) continue;
      const father = hole % 2 === 0;
      const closed = father && !!child.father_unknown;
      if (!closed && !opt.coverage && !opt.blanks) continue;
      // otec zapsaný jako neznámý je vidět vždy, místa nad ním jen s ostatními prázdnými
      const to = opt.coverage || opt.blanks ? G : first;
      for (let g = first; g <= to; g++) {
        const width = 2 ** (g - first);
        const from = (hole - 2 ** first) * width;
        const s = side(g, from);
        const gap = { child, father, closed, direct: g === first };
        const look = closed
          ? { fill: CLOSED, gap }
          : colors === "line"
            ? { fill: UNKNOWN[s], tint: s ? ("mother" as const) : ("father" as const), gap }
            : { fill: UNKNOWN_GRAY, tint: "gray" as const, gap };
        if (closed && g === first) cell(g, from, from + 1, look, unknownSlot(labels.fatherUnknown));
        else if (closed || g >= MERGE_FROM) cell(g, from, from + width, look);
        else for (let i = from; i < from + width; i++) cell(g, i, i + 1, look);
      }
    }
  }
  for (const s of segments) if (s.gap) for (const l of s.lines) l.bold = false;

  // čtvrtiny podle prarodičů: silnější mezery (kam až sahají výseče) a na obvodu příjmení
  const rays: FanLayout["rays"] = [];
  for (const q of span === 360 ? [0, 1, 2, 3] : [1, 2, 3]) {
    const a = start + (q * span) / 4;
    const touches = (edge: number) => Math.abs(edge - a) < 0.01 || Math.abs(edge - a - 360) < 0.01;
    const end = Math.max(0, ...segments.filter((s) => s.number > 1 && (touches(s.a1) || touches(s.a2))).map((s) => s.r2));
    // mezi prarodiči jednoho rodiče začíná čára až za rodičem
    const from = q % 2 ? CENTER_R + ringWidth(1) : CENTER_R;
    if (end <= from) continue;
    const [x1, y1] = pt(from, a);
    const [x2, y2] = pt(end, a);
    rays.push({ x1: f(x1), y1: f(y1), x2: f(x2), y2: f(y2) });
  }
  const marks: FanLayout["marks"] = [];
  const nameSize = f(Math.min(26, Math.max(18, R / 30)));
  if (G > 1) {
    for (let q = 0; q < 4; q++) {
      const grandparent = slots.get(4 + q);
      // u babičky příjmení jejího otce, vdaná ho mívá po manželovi
      const surname = (q % 2 ? slots.get((4 + q) * 2)?.surname : "") || grandparent?.surname;
      if (!surname) continue;
      const mid = start + ((q + 0.5) * span) / 4;
      const norm = ((mid % 360) + 360) % 360;
      const [x, y] = pt(R + (norm > 0 && norm < 180 ? 8 + nameSize * 0.95 : 13), mid);
      marks.push({ x: f(x), y: f(y), angle: f(upright(mid, true)), text: surname, size: nameSize, bold: true });
    }
  }
  // čísla generací podél spodních okrajů
  if (span !== 360) {
    for (let g = 1; g <= G; g++) {
      for (const [edge, dir] of [[start, -1], [start + span, 1]]) {
        const [x, y] = pt(inner[g] + ringWidth(g) / 2, edge);
        const [ox, oy] = pt(16, edge + dir * 90);
        marks.push({ x: f(x + ox), y: f(y + oy + 5), angle: 0, text: String(g), size: 14, bold: false });
      }
    }
  }

  // rozměry: celý kruh vějíře i s příjmeními, osoba uprostřed a čísla generací pod ní
  const points: [number, number][] = [[0, G && span !== 360 ? 24 : 0], [0, -CENTER_R]];
  for (let a = start; a <= start + span + 0.01; a += 15) points.push(pt(G > 1 ? R + 14 + nameSize : R, a));
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const minX = Math.min(...xs);
  const minY = Math.min(...ys);

  const closed = segments.some((s) => s.gap?.closed);
  const legend: FanLegendItem[] = [];
  if (colors === "country") {
    legend.push(...order.map((c) => ({ label: c, color: countryColor.get(c)! })));
    if (drawn.some((s) => !s.country)) legend.push({ label: labels.unknownCountry, color: NO_COUNTRY });
  } else if (opt.coverage) {
    legend.push(colors === "line" ? { label: labels.known, color: KNOWN[0], second: KNOWN[1] } : { label: labels.known, color: "#ffffff" });
  } else if (colors === "line" && drawn.length > 1) {
    legend.push({ label: labels.paternal, color: KNOWN[0] }, { label: labels.maternal, color: KNOWN[1] });
  }
  if (opt.coverage) {
    legend.push(colors === "line" ? { label: labels.unknown, color: UNKNOWN[0], second: UNKNOWN[1], tint: "line" } : { label: labels.unknown, color: UNKNOWN_GRAY, tint: "gray" });
    if (closed) legend.push({ label: labels.closed, color: CLOSED });
  }
  return {
    segments,
    rays,
    marks,
    pattern: closed ? CLOSED_PATTERN : undefined,
    edge: colors === "none" ? "#b9bec6" : undefined,
    minX: f(minX),
    minY: f(minY),
    width: f(Math.max(...xs) - minX),
    height: f(Math.max(...ys) - minY),
    legend,
  };
}
