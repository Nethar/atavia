// SVG časové osy: na obrazovce i pro tisk a export (stejný výstup, světlé barvy
// pro papír, písmo Noto Sans je součástí programu).
import type { TimelineData, TimelinePerson } from "./types";
import { escapeXml } from "$lib/util";

/** Událost v pozadí s již převedenými roky (konec null = jeden den). */
export interface Backdrop {
  from: number;
  to: number | null;
  name: string;
  color: string;
}

export interface TimelineOptions {
  /** Šířka jednoho roku v pixelech. */
  pxPerYear: number;
  /** Výška řádku osoby. */
  rowH: number;
  events: Backdrop[];
  title?: string;
  /** Popis spojnice sňatku (titulek po najetí myší). */
  marriageLabel: (year: number | null) => string;
  /** Text odhadnutého data v titulku. */
  estimated: string;
  /** Identifikátor (ID) před jménem osoby, jako v seznamu osob (chybí = bez ID). */
  ident?: (id: number) => string | undefined;
}

const PAD = 16;
/** Nejmenší a největší šířka sloupce jmen (podle nejdelšího jména). */
const NAME_MIN = 120;
const NAME_MAX = 380;
const AXIS_H = 22;
const LANE_H = 14;
const MAX_LANES = 4;
const BRANCH_GAP = 8;

const COLORS: Record<string, string> = { M: "#5b8bd6", F: "#d6708f" };

/** Hrubý odhad šířky textu v Noto Sans. */
function textW(s: string, size: number): number {
  return s.length * size * 0.56;
}

function step(pxPerYear: number): number {
  for (const s of [1, 2, 5, 10, 20, 25, 50, 100]) if (s * pxPerYear >= 44) return s;
  return 200;
}

function yearText(p: TimelinePerson): string {
  const a = `${p.from_estimated ? "~" : ""}${Math.floor(p.from)}`;
  if (p.living && !p.to_estimated) return `${a} –`;
  return `${a} – ${p.to_estimated ? "~" : ""}${Math.floor(p.to)}`;
}

/** Časová osa jako SVG s rozměry a částmi, které na obrazovce zůstávají při posouvání na místě. */
export interface TimelineSvg {
  svg: string;
  width: number;
  height: number;
  /** Výška záhlaví (události a osa let) a šířka sloupce se jmény. */
  headH: number;
  nameW: number;
  /** Záhlaví a sloupec jmen zvlášť (ukotvené na obrazovce, jako ukotvené příčky v Excelu). */
  head: string;
  side: string;
}

/** Vrátí SVG a jeho rozměry. Řádky osob mají `data-id` pro kliknutí. */
export function timelineSvg(data: TimelineData, opt: TimelineOptions): TimelineSvg {
  const ps = data.persons;
  const maxY = Math.max(...ps.map((p) => p.to));
  const s = step(opt.pxPerYear);
  const start = Math.floor(Math.min(...ps.map((p) => p.from)) / s) * s - s;
  const end = Math.ceil(maxY / s) * s + s;
  const ppy = opt.pxPerYear;
  const titleH = opt.title ? 34 : 0;
  const font = Math.min(13, Math.max(9, opt.rowH - 6));
  const indentOf = (p: TimelinePerson) => Math.min(p.depth, 8) * 8;
  const idOf = (p: TimelinePerson) => opt.ident?.(p.id)?.trim() || "";
  const label = (p: TimelinePerson) => `${idOf(p) ? `${idOf(p)}  ` : ""}${p.name || "?"}`;
  // sloupec jmen tak široký, aby se vešlo nejdelší jméno (i s odsazením potomků), nejvýš NAME_MAX
  const nameW = Math.ceil(Math.min(NAME_MAX, Math.max(NAME_MIN, ...ps.map((p) => indentOf(p) + textW(label(p), font) + 12))));
  const x0 = PAD + nameW;
  const x = (year: number) => x0 + (year - start) * ppy;

  // popisky událostí v pruzích nad osou, aby se nepřekrývaly
  const shown = opt.events
    .filter((e) => (e.to ?? e.from) >= start && e.from <= end)
    .sort((a, b) => a.from - b.from);
  const laneEnd: number[] = [];
  const labels: { e: Backdrop; lane: number }[] = [];
  for (const e of shown) {
    const lx = Math.max(x(e.from), x0) + 2;
    const w = textW(e.name, 10) + 8;
    let lane = laneEnd.findIndex((r) => r <= lx);
    if (lane === -1 && laneEnd.length < MAX_LANES) lane = laneEnd.push(0) - 1;
    if (lane === -1) continue;
    laneEnd[lane] = lx + w;
    labels.push({ e, lane });
  }
  const lanesH = laneEnd.length * LANE_H + (laneEnd.length ? 4 : 0);
  const top = PAD + titleH + lanesH + AXIS_H;

  // řádky: mezi rodovými větvemi malá mezera
  const rowY = new Map<number, number>();
  let y = top;
  const separators: number[] = [];
  ps.forEach((p, i) => {
    if (i > 0 && p.branch !== ps[i - 1].branch) {
      separators.push(y + BRANCH_GAP / 2);
      y += BRANCH_GAP;
    }
    rowY.set(p.id, y);
    y += opt.rowH;
  });
  const bottom = y;
  const width = Math.ceil(x(end) + PAD);
  const height = Math.ceil(bottom + PAD);
  const mid = (id: number) => (rowY.get(id) ?? 0) + opt.rowH / 2;
  const barH = Math.max(6, opt.rowH - 6);

  const out: string[] = [];
  // ukotvené záhlaví a sloupec jmen pro obrazovku (stejné prvky jako v celém SVG)
  const head: string[] = [];
  const side: string[] = [];
  out.push(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" font-family="Noto Sans">`,
  );
  out.push(
    `<defs><linearGradient id="fadeL"><stop offset="0" stop-color="#fff" stop-opacity="0.85"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient>` +
      `<linearGradient id="fadeR"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#fff" stop-opacity="0.85"/></linearGradient></defs>`,
  );
  out.push(`<rect width="${width}" height="${height}" fill="#ffffff"/>`);
  const headH = top + 1;
  head.push(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${headH}" viewBox="0 0 ${width} ${headH}" font-family="Noto Sans"><rect width="${width}" height="${headH}" fill="#ffffff"/>`);
  side.push(`<svg xmlns="http://www.w3.org/2000/svg" width="${x0}" height="${height}" viewBox="0 0 ${x0} ${height}" font-family="Noto Sans"><rect width="${x0}" height="${height}" fill="#ffffff"/>`);
  if (opt.title) {
    out.push(`<text x="${PAD}" y="${PAD + 20}" font-size="20" font-weight="bold" fill="#222">${escapeXml(opt.title)}</text>`);
  }

  // události v pozadí
  const bandTop = PAD + titleH;
  for (const e of shown) {
    const a = Math.max(x(e.from), x0);
    const c = escapeXml(e.color);
    const tip = `<title>${escapeXml(e.name)}</title>`;
    if (e.to === null || (e.to - e.from) * ppy < 2) {
      out.push(
        `<line x1="${x(e.from)}" y1="${top}" x2="${x(e.from)}" y2="${bottom}" stroke="${c}" stroke-opacity="0.55" stroke-width="1.5">${tip}</line>`,
      );
    } else {
      const b = Math.min(x(e.to), x(end));
      out.push(
        `<rect x="${a}" y="${top}" width="${Math.max(1, b - a)}" height="${bottom - top}" fill="${c}" fill-opacity="0.1">${tip}</rect>`,
      );
    }
  }
  for (const { e, lane } of labels) {
    const lx = Math.max(x(e.from), x0);
    const ly = bandTop + lane * LANE_H + 11;
    const label =
      `<line x1="${lx}" y1="${ly - 9}" x2="${lx}" y2="${top}" stroke="${escapeXml(e.color)}" stroke-opacity="0.45"/>` +
        `<text x="${lx + 3}" y="${ly}" font-size="10" fill="${escapeXml(e.color)}">${escapeXml(e.name)}<title>${escapeXml(e.name)}</title></text>`;
    out.push(label);
    head.push(label);
  }

  // osa let a mřížka
  const axisY = top - 6;
  for (let yr = start; yr <= end; yr += s) {
    const gx = x(yr);
    out.push(`<line x1="${gx}" y1="${top}" x2="${gx}" y2="${bottom}" stroke="#e5e7eb"/>`);
    const label = `<text x="${gx}" y="${axisY}" font-size="11" fill="#555" text-anchor="middle">${yr}</text>`;
    out.push(label);
    head.push(label);
  }
  const axis = `<line x1="${x0}" y1="${top}" x2="${x(end)}" y2="${top}" stroke="#9ca3af"/>`;
  out.push(axis);
  head.push(axis);
  const now = new Date().getFullYear() + new Date().getMonth() / 12;
  if (now <= end) {
    out.push(
      `<line x1="${x(now)}" y1="${top}" x2="${x(now)}" y2="${bottom}" stroke="#ef4444" stroke-opacity="0.5" stroke-dasharray="3 3"/>`,
    );
  }
  for (const sy of separators) {
    out.push(`<line x1="${PAD}" y1="${sy}" x2="${x(end)}" y2="${sy}" stroke="#cbd5e1"/>`);
    side.push(`<line x1="${PAD}" y1="${sy}" x2="${x0}" y2="${sy}" stroke="#cbd5e1"/>`);
  }

  // spojnice rodič → dítě (u narození dítěte)
  for (const p of ps) {
    for (const par of p.parents) {
      if (!rowY.has(par)) continue;
      const cx = x(p.from);
      out.push(`<line x1="${cx}" y1="${mid(par)}" x2="${cx}" y2="${mid(p.id)}" stroke="#94a3b8" stroke-width="1"/>`);
      out.push(`<circle cx="${cx}" cy="${mid(par)}" r="1.8" fill="#64748b"/>`);
    }
  }
  // osoby
  for (const p of ps) {
    const ry = rowY.get(p.id)!;
    const by = ry + (opt.rowH - barH) / 2;
    const a = x(p.from);
    const w = Math.max(2, x(p.to) - a);
    const color = COLORS[p.sex] ?? "#9aa0a6";
    const years = yearText(p);
    const tip = `<title>${escapeXml(p.name)}: ${escapeXml(years)}${p.from_estimated || p.to_estimated ? ` (${escapeXml(opt.estimated)})` : ""}</title>`;
    const indent = indentOf(p);
    const ident = idOf(p);
    let name = p.name || "?";
    const maxChars = Math.floor((nameW - indent - 8) / (font * 0.56)) - (ident ? ident.length + 2 : 0);
    if (name.length > maxChars) name = name.slice(0, Math.max(1, maxChars - 1)) + "…";
    out.push(`<g class="person" data-id="${p.id}">${tip}`);
    out.push(`<rect x="${PAD}" y="${ry}" width="${x(end) - PAD}" height="${opt.rowH}" fill="#000" fill-opacity="0"/>`);
    const nameText = `<text x="${PAD + indent}" y="${ry + opt.rowH / 2 + font * 0.35}" font-size="${font}" fill="#1f2937">${ident ? `<tspan fill="#6b7280">${escapeXml(ident)}</tspan>  ` : ""}${escapeXml(name)}</text>`;
    out.push(nameText);
    side.push(
      `<g class="person" data-id="${p.id}">${tip}<rect x="0" y="${ry}" width="${x0}" height="${opt.rowH}" fill="#000" fill-opacity="0"/>${nameText}</g>`,
    );
    out.push(`<rect x="${a}" y="${by}" width="${w}" height="${barH}" rx="${Math.min(3, barH / 2)}" fill="${color}"/>`);
    const fade = Math.min(40, w / 2);
    if (p.from_estimated) out.push(`<rect x="${a}" y="${by}" width="${fade}" height="${barH}" fill="url(#fadeL)"/>`);
    if (p.to_estimated) out.push(`<rect x="${a + w - fade}" y="${by}" width="${fade}" height="${barH}" fill="url(#fadeR)"/>`);
    if (opt.rowH >= 14) {
      out.push(
        `<text x="${a + w + 4}" y="${ry + opt.rowH / 2 + 3.5}" font-size="${Math.min(10, font)}" fill="#6b7280">${escapeXml(years)}</text>`,
      );
    }
    out.push(`</g>`);
  }
  // sňatky nad úsečkami, aby byly vidět
  for (const m of data.marriages) {
    if (m.year === null || !rowY.has(m.a) || !rowY.has(m.b)) continue;
    const mx = x(m.year);
    out.push(
      `<line x1="${mx}" y1="${mid(m.a)}" x2="${mx}" y2="${mid(m.b)}" stroke="#b45309" stroke-width="1.5" stroke-dasharray="3 2"><title>${escapeXml(opt.marriageLabel(m.year))}</title></line>`,
    );
  }

  out.push(`</svg>`);
  head.push(`</svg>`);
  side.push(`</svg>`);
  return { svg: out.join(""), width, height, headH, nameW: x0, head: head.join(""), side: side.join("") };
}
