// Pruhy pokrytí a souhrn pod vějířem v tisku a exportu.
import { locale } from "$lib/i18n";
import { escapeXml } from "$lib/util";
import type { Footer } from "../fan-chart/fanSvg";
import { tx as gapsTx } from "../gaps/texts";
import { coveragePercent, coverageRows, coverageTotal, type Coverage } from "./coverage";
import { tx } from "./texts";

const ROW = 26;
const HEAD = 78;

export function coverageFooter(data: Coverage, shown: number): Footer | undefined {
  if (!data.people) return undefined;
  const x = tx();
  const n = (v: number) => v.toLocaleString(locale());
  const rows = coverageRows(data.generations);
  const total = coverageTotal(data.generations, shown);
  const text = (px: number, py: number, value: string, attrs = "") =>
    `<text x="${Math.round(px)}" y="${py}" font-size="15" fill="#33363b" ${attrs}>${escapeXml(value)}</text>`;
  return {
    height: HEAD + rows.length * ROW + 8,
    svg: (width) => {
      // sloupce: generace, pruh, procento, počet, zbývá
      const bar = width * 0.2;
      const barW = width * 0.38;
      const out = [
        text(0, 34, `${n(data.people)} ${x.people(data.people)} (${x.documented(n(data.documented))})`, 'font-weight="bold"'),
        text(0, 58, `${coveragePercent(total.known, total.expected)} ${x.upTo(total.upTo)} (${x.ofPossible(n(total.known), n(total.expected))})`, 'font-weight="bold"'),
      ];
      rows.forEach((r, i) => {
        const y = HEAD + i * ROW;
        out.push(
          text(0, y + 15, r.to === null ? x.andOlder(r.from) : gapsTx().generation(r.from)),
          `<rect x="${bar}" y="${y + 3}" width="${barW}" height="14" rx="4" fill="#e0e8f7"/>`,
          r.known ? `<rect x="${bar}" y="${y + 3}" width="${Math.max(2, (barW * r.known) / r.expected)}" height="14" rx="${Math.min(4, (barW * r.known) / r.expected / 2)}" fill="#336fc9"/>` : "",
          text(width * 0.67, y + 15, coveragePercent(r.known, r.expected), 'text-anchor="end" font-weight="bold"'),
          text(width * 0.83, y + 15, x.ofCount(n(r.known), n(r.expected)), 'text-anchor="end"'),
          text(width, y + 15, r.done ? x.done : r.remaining ? x.remaining(n(r.remaining)) : "", 'text-anchor="end"'),
        );
      });
      return out.join("");
    },
  };
}
