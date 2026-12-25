// Řádky a legenda volby „Co je doložené“ v tisku a exportu stromu.
import { escapeXml } from "$lib/util";
import { t } from "$lib/i18n";
import { EXTRA_ICONS, nameMarkBox, PRINT_TONES, ROW_BASE, ROW_H, ROW_TEXT, type Extra, type FactRow, type LegendParts, type RowTone } from "./rows";
import { tx } from "./texts";

const check = (x: number, y: number) =>
  `<path d="M${x} ${y}l3 3l5.5 -7" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>`;

const icon = (kind: Extra) =>
  `<path d="${EXTRA_ICONS[kind]}" fill="none" stroke="${PRINT_TONES.plain.ink}" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/>`;

export function rowSvg(r: FactRow): string {
  const { fill, ink } = PRINT_TONES[r.tone];
  const text = (x: number, s: string, more = "") => `<text x="${x}" y="${ROW_BASE}" font-size="11.5" fill="${ink}"${more}>${escapeXml(s)}</text>`;
  return [
    `<g transform="translate(${r.x} ${r.y})">`,
    r.tone === "plain" ? "" : `<rect width="${r.w}" height="${ROW_H}" rx="5" fill="${fill}"/>`,
    r.extra ? icon(r.extra.kind) + text(ROW_TEXT, r.text) : r.letter ? text(7, r.letter, ' font-weight="bold"') + text(ROW_TEXT, r.text) : text(r.w / 2, r.text, ' text-anchor="middle"'),
    r.tone === "record" ? check(r.w - 15, 10.5) : "",
    `</g>`,
  ].join("");
}

/** Podklad jména neověřeného rodiče v boxu šířky `w`. */
export function nameMarkSvg(w: number): string {
  const r = nameMarkBox(w);
  return `<rect x="${r.x}" y="${r.y}" width="${r.w}" height="${r.h}" rx="${r.rx}" fill="${PRINT_TONES.known.fill}"/>`;
}

/** Výška legendy nad stromem i s mezerou pod ní. */
export const LEGEND_H = 34;
/** Šířka znaku (odhad, písmo 12 bodů). */
const CHAR = 6.8;

function parts(): { items: { tone: RowTone; text: string }[]; letters: { letter: string; text: string }[] } {
  const l = tx();
  return {
    items: [
      { tone: "record", text: l.record },
      { tone: "known", text: l.known },
      { tone: "unknown", text: l.unknown },
    ],
    letters: (["birth", "marriage", "death"] as const).map((k) => ({ letter: l.letters[k], text: l.names[k] })),
  };
}

/** Legenda od bodu [0, 0] doprava a její šířka. */
export function legendSvg({ extras, unverified }: LegendParts): { svg: string; width: number } {
  const { items, letters } = parts();
  const out: string[] = [];
  let x = 0;
  for (const i of items) {
    out.push(`<rect x="${x}" y="0" width="24" height="16" rx="4" fill="${PRINT_TONES[i.tone].fill}"/>`);
    if (i.tone === "record") out.push(check(x + 8, 8.5));
    out.push(`<text x="${x + 31}" y="12.5" font-size="12" fill="#1d2025">${escapeXml(i.text)}</text>`);
    x += 31 + i.text.length * CHAR + 16;
  }
  if (unverified) {
    const { nameSample, unverifiedParent } = tx();
    const w = Math.ceil(nameSample.length * CHAR + 12);
    out.push(`<rect x="${x}" y="0" width="${w}" height="16" rx="4" fill="${PRINT_TONES.known.fill}"/>`);
    out.push(`<text x="${x + w / 2}" y="12.3" font-size="11.5" font-weight="bold" text-anchor="middle" fill="${PRINT_TONES.known.ink}">${escapeXml(nameSample)}</text>`);
    out.push(`<text x="${x + w + 7}" y="12.5" font-size="12" fill="#1d2025">${escapeXml(unverifiedParent.parent)}</text>`);
    x += w + 7 + unverifiedParent.parent.length * CHAR + 16;
  }
  for (const l of letters) {
    out.push(`<text x="${x}" y="12.5" font-size="12" font-weight="bold" fill="#1d2025">${escapeXml(l.letter)}</text>`);
    out.push(`<text x="${x + 13}" y="12.5" font-size="12" fill="#5f6670">${escapeXml(l.text)}</text>`);
    x += 13 + l.text.length * CHAR + 12;
  }
  for (const kind of extras) {
    const text = t().boxTokens[kind];
    out.push(`<g transform="translate(${x - 5} -1.8)">${icon(kind)}</g>`);
    out.push(`<text x="${x + 15}" y="12.5" font-size="12" fill="#5f6670">${escapeXml(text)}</text>`);
    x += 15 + text.length * CHAR + 12;
  }
  return { svg: out.join(""), width: Math.ceil(x) };
}

/** Rozměry stromu v tisku: s legendou je vyšší a aspoň tak široký jako ona. */
export function printedSize(layout: { width: number; height: number; legend?: LegendParts }): { width: number; height: number } {
  if (!layout.legend) return { width: layout.width, height: layout.height };
  return { width: Math.max(layout.width, legendSvg(layout.legend).width), height: layout.height + LEGEND_H };
}
