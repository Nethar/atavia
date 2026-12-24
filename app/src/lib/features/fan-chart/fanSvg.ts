// Samostatné SVG vějířového grafu pro tisk a export (PDF, PNG, SVG):
// stejné rozvržení jako v okně, písmo Noto Sans (je součástí programu).
import type { FanLayout } from "./fanLayout";
import { escapeXml } from "$lib/util";
import { svgFrame, type Crop } from "$lib/features/tree-image/size";

/** Okraj kolem grafu; stejný jako u stromů, aby seděl odhad velikosti v okně tisku. */
const PAD = 24;
const TITLE_H = 40;
const LEGEND_ROW = 20;

/** Výška legendy pod grafem (řádky po čtyřech položkách). */
export function legendHeight(layout: FanLayout): number {
  return layout.legend.length ? Math.ceil(layout.legend.length / 4) * LEGEND_ROW + 12 : 0;
}

export function fanSvg(layout: FanLayout, opt: { title?: string; crop?: Crop } = {}): string {
  const titleH = opt.title ? TITLE_H : 0;
  const legendH = legendHeight(layout);
  const w = Math.ceil(layout.width + 2 * PAD);
  const h = Math.ceil(layout.height + legendH + 2 * PAD + titleH);
  const dx = PAD - layout.minX;
  const dy = PAD + titleH - layout.minY;
  const out: string[] = [];
  out.push(
    `<svg xmlns="http://www.w3.org/2000/svg" ${svgFrame(w, h, opt.crop, dx, dy)} font-family="Noto Sans">`,
  );
  out.push(`<rect width="${w}" height="${h}" fill="#ffffff"/>`);
  if (opt.title) {
    out.push(`<text x="${w / 2}" y="${PAD + 18}" font-size="22" font-weight="bold" fill="#222" text-anchor="middle">${escapeXml(opt.title)}</text>`);
  }
  out.push(`<g transform="translate(${dx} ${dy})">`);
  for (const s of layout.segments) {
    out.push(`<path d="${s.d}" fill="${s.fill}" stroke="#ffffff" stroke-width="${s.stroke}"/>`);
  }
  for (const s of layout.segments) {
    if (!s.lines.length) continue;
    out.push(`<g transform="translate(${s.x} ${s.y}) rotate(${s.angle})">`);
    for (const l of s.lines) {
      out.push(
        `<text x="0" y="${l.y}" font-size="${l.size}" text-anchor="middle"${l.bold ? ' font-weight="bold" fill="#1d2025"' : ' fill="#3f444b"'}>${escapeXml(l.text)}</text>`,
      );
    }
    out.push(`</g>`);
  }
  out.push(`</g>`);
  // legenda barev
  const colW = layout.width / 4;
  (opt.crop ? [] : layout.legend).forEach((item, i) => {
    const x = PAD + (i % 4) * colW;
    const y = PAD + titleH + layout.height + 12 + Math.floor(i / 4) * LEGEND_ROW;
    out.push(`<rect x="${x}" y="${y}" width="14" height="14" rx="3" fill="${item.color}" stroke="#b9bec6"/>`);
    out.push(`<text x="${x + 20}" y="${y + 11.5}" font-size="12" fill="#33363b">${escapeXml(item.label)}</text>`);
  });
  out.push(`</svg>`);
  return out.join("\n");
}
