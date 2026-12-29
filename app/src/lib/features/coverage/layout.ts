// Rozvržení vějíře s volbou Pokrytí: stejně široká mezikruží, plná barva = známe, světlá =
// zatím neznáme, šrafy = dál to nejde (nad otcem zapsaným jako neznámý). Tvar výsledku je
// společný s běžným vějířem, takže ho kreslí stejné okno i tisk (fanSvg.ts).
import { CENTER_R, fitLines, pt, rootSegment, sector, type FanChartData, type FanLayout, type FanSegment, type FanSlot, type FanSpan } from "../fan-chart/fanLayout";

const RING = 66;
/** Do které generace se do políček vejde jméno. */
const NAMED = 3;
/** Od které generace se sousední prázdná políčka nad stejným místem kreslí jako jedno. */
const MERGE_FROM = 9;

const KNOWN = ["#336fc9", "#c04a76"];
const UNKNOWN = ["#dbe7f8", "#f8dfe7"];
/** Šrafy; vzor s tímto id je v okně i v tisku. */
export const CLOSED_ID = "coverage-closed";
const CLOSED = `url(#${CLOSED_ID})`;
export const CLOSED_PATTERN =
  `<pattern id="${CLOSED_ID}" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">` +
  `<rect width="7" height="7" fill="#e4e6ea"/><rect width="2.6" height="7" fill="#a9afb8"/></pattern>`;

const f = (n: number) => Math.round(n * 100) / 100;

export function coverageLayout(
  data: FanChartData,
  opt: { span: FanSpan; generations: number; labels: { known: string; unknown: string; closed: string } },
): FanLayout {
  const { span } = opt;
  const G = opt.generations;
  const start = -90 - span / 2;
  const slots = new Map(data.slots.map((s) => [s.number, s]));
  const segments: FanSegment[] = [];
  const root = slots.get(1);
  if (root) segments.push(rootSegment(root, span, "#fff4cc"));

  /** Políčka `from`–`to` (bez posledního) jedné generace. */
  const cell = (g: number, from: number, to: number, rest: Partial<FanSegment> & { fill: string }) => {
    const step = span / 2 ** g;
    const a1 = start + from * step;
    const a2 = start + to * step;
    const r1 = CENTER_R + (g - 1) * RING;
    const r2 = r1 + RING;
    const [x, y] = pt((r1 + r2) / 2, (a1 + a2) / 2);
    segments.push({
      key: `c${g}-${from}`,
      number: 2 ** g + from,
      generation: g,
      slot: null,
      d: sector(r1, r2, a1, a2),
      x: f(x),
      y: f(y),
      angle: 0,
      lines: [],
      stroke: f(Math.min(1.5, ((step * Math.PI) / 180) * r1 * 0.15)),
      r1,
      r2,
      a1,
      a2,
      ...rest,
    });
  };
  const side = (g: number, i: number) => (i < 2 ** (g - 1) ? 0 : 1);

  const known = data.slots.filter((s) => s.number > 1 && s.number < 2 ** (G + 1));
  for (const slot of known) {
    const g = Math.floor(Math.log2(slot.number));
    const i = slot.number - 2 ** g;
    const step = span / 2 ** g;
    const mid = start + (i + 0.5) * step;
    const norm = ((mid % 360) + 360) % 360;
    const r1 = CENTER_R + (g - 1) * RING;
    const arc = ((step * Math.PI) / 180) * r1;
    cell(g, i, i + 1, {
      slot,
      fill: KNOWN[side(g, i)],
      ink: "#ffffff",
      angle: f(norm > 0 && norm < 180 ? mid - 90 : mid + 90),
      lines: g <= NAMED ? fitLines(slot, (arc + 20) * 0.9, RING * 0.88, 14) : [],
    });
  }
  // prázdná místa: každé začíná u chybějícího rodiče známé osoby a pokračuje až k okraji
  for (const child of data.slots) {
    for (const hole of [child.number * 2, child.number * 2 + 1]) {
      const first = Math.floor(Math.log2(hole));
      if (first > G || slots.has(hole)) continue;
      const father = hole % 2 === 0;
      const closed = father && !!child.father_unknown;
      for (let g = first; g <= G; g++) {
        const width = 2 ** (g - first);
        const from = (hole - 2 ** first) * width;
        const rest = { fill: closed ? CLOSED : UNKNOWN[side(g, from)], gap: { child, father, closed, direct: g === first } };
        if (closed || g >= MERGE_FROM) cell(g, from, from + width, rest);
        else for (let i = from; i < from + width; i++) cell(g, i, i + 1, rest);
      }
    }
  }

  const R = CENTER_R + G * RING;
  // čtvrtiny podle prarodičů: silnější mezery a na obvodu příjmení
  const rays = (span === 360 ? [0, 1, 2, 3] : [1, 2, 3]).map((q) => {
    const a = start + (q * span) / 4;
    // mezi prarodiči jednoho rodiče začíná čára až za rodičem
    const [x1, y1] = pt(q % 2 ? CENTER_R + RING : CENTER_R, a);
    const [x2, y2] = pt(R, a);
    return { x1: f(x1), y1: f(y1), x2: f(x2), y2: f(y2) };
  });
  const marks: NonNullable<FanLayout["marks"]> = [];
  for (let q = 0; q < 4; q++) {
    const grandparent: FanSlot | undefined = slots.get(4 + q);
    // u babičky příjmení jejího otce, vdaná ho mívá po manželovi
    const surname = (q % 2 ? slots.get((4 + q) * 2)?.surname : "") || grandparent?.surname;
    if (!surname) continue;
    const mid = start + ((q + 0.5) * span) / 4;
    const norm = ((mid % 360) + 360) % 360;
    const below = norm > 0 && norm < 180;
    const [x, y] = pt(R + (below ? 27 : 13), mid);
    marks.push({ x: f(x), y: f(y), angle: f(below ? mid - 90 : mid + 90), text: surname, size: 20, bold: true });
  }
  // čísla generací podél spodních okrajů
  if (span !== 360) {
    for (let g = 1; g <= G; g++) {
      const r = CENTER_R + (g - 0.5) * RING;
      for (const [edge, dir] of [[start, -1], [start + span, 1]]) {
        const [x, y] = pt(r, edge);
        const [ox, oy] = pt(16, edge + dir * 90);
        marks.push({ x: f(x + ox), y: f(y + oy + 5), angle: 0, text: String(g), size: 14, bold: false });
      }
    }
  }

  const points: [number, number][] = [[0, 24], [0, -CENTER_R]];
  for (let a = start; a <= start + span + 0.01; a += 15) points.push(pt(R + 34, a));
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const minX = Math.min(...xs);
  const minY = Math.min(...ys);
  return {
    segments,
    rays,
    marks,
    pattern: CLOSED_PATTERN,
    minX: f(minX),
    minY: f(minY),
    width: f(Math.max(...xs) - minX),
    height: f(Math.max(...ys) - minY),
    legend: [
      { label: opt.labels.known, color: KNOWN[0], second: KNOWN[1] },
      { label: opt.labels.unknown, color: UNKNOWN[0], second: UNKNOWN[1] },
      ...(segments.some((s) => s.gap?.closed) ? [{ label: opt.labels.closed, color: CLOSED }] : []),
    ],
  };
}
