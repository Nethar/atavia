// Samostatné SVG stromu pro tisk a export: stejné rozvržení jako na obrazovce,
// světlé barvy pro papír, písmo Noto Sans nebo vybrané ve Vzhledu boxů (jsou součástí programu) a portréty
// odkazované jako „media:ID“ (obsah doplní jádro při převodu do PDF/PNG).
import { boxGeometry, dupColor, labelSpot } from "./boxStyle";
import { focusOf } from "./features/portrait-focus/focus.svelte";
import { imageRect } from "./features/portrait-focus/geometry";
import { NAME_MARK_SHIFT, PRINT_TONES } from "./features/evidence/rows";
import { LEGEND_H, legendSvg, nameMarkSvg, printedSize, rowSvg } from "./features/evidence/svg";
import { ANCESTOR_PRINT, YOUNG_PRINT } from "./features/marks/marks.svelte";
import { BADGE_R, BOX_H as DEFAULT_H, BOX_W as DEFAULT_W, splitName, years, type Layout } from "./treeLayout";
import { t } from "$lib/i18n";
import { escapeXml } from "$lib/util";
import { printFamily } from "./features/tree-font/fonts.svelte";
import { svgFrame, type Crop } from "./features/tree-image/size";

const PAD = 24;
/** Pozadí boxů každé druhé generace v tisku a exportu (střídání pozadí, Vzhled boxů). */
const ALT_PRINT = "#edf1f8";

export interface TreeSvgOptions {
  /** Nadpis nad stromem (prázdný = bez nadpisu). */
  title?: string;
  /** Portréty v boxech. */
  portraits?: boolean;
  /** Odkazy na portréty pro prohlížeč (export SVG) místo „media:ID“. */
  imageUrl?: (mediaId: number) => string;
  /** Jen výřez stromu, bez okrajů, nadpisu a legendy. */
  crop?: Crop;
}

export function treeSvg(layout: Layout, opt: TreeSvgOptions = {}): string {
  const titleH = opt.title ? 40 : 0;
  const size = printedSize(layout);
  const w = Math.ceil(size.width + 2 * PAD);
  const h = Math.ceil(size.height + 2 * PAD + titleH);
  // strom užší než legenda je pod ní uprostřed
  const dx = PAD + (size.width - layout.width) / 2 - layout.minX;
  const dy = PAD + titleH + (layout.legend ? LEGEND_H : 0) - layout.minY;
  const out: string[] = [];
  out.push(
    `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" ${svgFrame(w, h, opt.crop, dx, dy)} font-family="${printFamily(layout.font)}">`,
  );
  out.push(`<rect width="${w}" height="${h}" fill="#ffffff"/>`);
  if (opt.title) {
    out.push(`<text x="${PAD}" y="${PAD + 18}" font-size="22" font-weight="bold" fill="#222">${escapeXml(opt.title)}</text>`);
  }
  if (layout.legend && !opt.crop) out.push(`<g transform="translate(${PAD} ${PAD + titleH})">${legendSvg(layout.legend).svg}</g>`);
  out.push(`<g transform="translate(${dx} ${dy})">`);
  for (const e of layout.edges) {
    const stroke = e.line ? escapeXml(e.color || "#33363b") : (e.tone ?? "#8a8f98");
    out.push(`<path d="${e.d}" fill="none" stroke="${stroke}" stroke-width="1.5"${e.dash ? ` stroke-dasharray="${e.dash}"` : ""}/>`);
  }
  for (const c of layout.comments ?? []) {
    out.push(
      `<rect x="${c.x}" y="${c.y}" width="${c.w}" height="${c.h}" rx="4" fill="${c.color || "#fffbd6"}" stroke="#d9c98a"/>`,
    );
    c.lines.forEach((line, i) => {
      out.push(`<text x="${c.x + 10}" y="${c.y + 22 + i * 16}" font-size="12.5" fill="#33363b">${escapeXml(line)}</text>`);
    });
  }
  let clip = 0;
  const BOX_W = layout.boxW ?? DEFAULT_W;
  const BOX_H = layout.boxH ?? DEFAULT_H;
  const photo = opt.portraits === false ? "none" : (layout.photo ?? "color");
  if (photo === "gray") {
    out.push(`<filter id="gray"><feColorMatrix type="saturate" values="0"/></filter>`);
  }
  // popisky svateb (na spojnici partnerů, s podkladem, aby čára text nepřeškrtla)
  for (const e of layout.edges) {
    if (!e.label?.length || !e.mid) continue;
    const at = { ...e, mid: e.mid };
    const lines = e.label;
    // spojnice napříč (partneři vedle sebe): řádky nad a pod ní, podél ní (na šířku, partner pod osobou) pod sebou
    const across = (layout.orientation === "horizontal") === !!e.depthwise;
    lines.forEach((line, i) => {
      if (!line) return;
      const { x, y, w } = labelSpot(at, i, across, BADGE_R);
      out.push(`<rect x="${x - w / 2}" y="${y - 10}" width="${w}" height="13" fill="#ffffff"/>`);
      out.push(`<text x="${x}" y="${y}" font-size="10.5" fill="#5f6670" text-anchor="middle">${escapeXml(line)}</text>`);
    });
  }
  // čísla svazků u osob s více svazky
  for (const e of layout.edges) {
    if (!e.badge || !e.mid) continue;
    out.push(
      `<g transform="translate(${e.mid[0]} ${e.mid[1]})"><circle r="${BADGE_R}" fill="${e.tone ?? "#8a8f98"}" stroke="#ffffff" stroke-width="1.5"/><text y="3.5" text-anchor="middle" font-size="10" font-weight="bold" fill="#ffffff">${e.badge}</text></g>`,
    );
  }
  for (const r of layout.pills ?? []) out.push(rowSvg(r));
  // prázdná místa pro neznámé předky: čárkovaný rámeček na vpisování a slabý proužek otec/matka
  for (const b of layout.blanks ?? []) {
    const bar = b.sex === "Male" ? "#4a86e8" : "#e06c9f";
    out.push(
      `<g transform="translate(${b.x} ${b.y})"><rect width="${b.w}" height="${BOX_H}" rx="8" ${b.unknown || b.partner ? 'fill="#eceef1" stroke="#9aa1ab"' : 'fill="#ffffff" stroke="#9aa1ab" stroke-dasharray="5 4"'}/><rect x="0" y="8" width="4" height="${BOX_H - 16}" fill="${bar}" opacity="0.35"/>${b.unknown || b.partner ? `<text x="${b.w / 2}" y="${BOX_H / 2 + 4}" font-size="12" font-style="italic" fill="#5f6670" text-anchor="middle">${escapeXml(b.partner ? t().card.unknownPartner : t().card.fatherUnknown)}</text>` : ""}${(b.rows ?? []).map(rowSvg).join("")}</g>`,
    );
  }
  for (const n of layout.nodes) {
    const p = n.person;
    const portrait = photo !== "none" && p.portrait !== null;
    const onTop = !!layout.portraitTop;
    const [given, surname] = splitName(p.name, portrait && !onTop);
    const lines = (n.lines ?? [{ text: given }, { text: surname, bold: true }, { text: years(p) }]).filter((l) => l.text);
    const geo = boxGeometry(n.w ?? BOX_W, n.headH ?? BOX_H, lines.length, portrait, onTop, layout.portraitShape);
    const tx = geo.textX + (n.nameMark ? NAME_MARK_SHIFT : 0);
    const top = geo.firstY;
    const anchor = geo.anchor === "middle" ? ' text-anchor="middle"' : "";
    const bar = p.sex === "Male" ? "#4a86e8" : p.sex === "Female" ? "#e06c9f" : "#9aa1ab";
    out.push(`<g transform="translate(${n.x} ${n.y})">`);
    // dítě zemřelé v útlém věku (vlastní barvy zobrazení mají přednost)
    // přímý předek domovské osoby má rámeček i při vlastní barvě boxu
    const mark = n.homeAncestor ? ANCESTOR_PRINT : n.young && !n.color ? YOUNG_PRINT : undefined;
    // každá druhá generace (Vzhled boxů) jemným odstínem, aby šel vidět i v tisku
    const fill = n.color ?? (n.root && !n.homeAncestor ? "#fffbe6" : (mark?.fill ?? n.genFill ?? (n.alt ? ALT_PRINT : "#ffffff")));
    const stroke = n.border ?? (n.root ? "#c9a227" : (mark?.stroke ?? "#b9bec6"));
    out.push(
      `<rect width="${n.w ?? BOX_W}" height="${BOX_H}" rx="8" fill="${escapeXml(fill)}" stroke="${escapeXml(stroke)}" stroke-width="${n.root || n.border || mark ? 2 : 1}"${n.repeat ? ' stroke-dasharray="5 3"' : ""}/>`,
    );
    out.push(`<rect x="0" y="8" width="4" height="${BOX_H - 16}" fill="${bar}"/>`);
    if (geo.image) {
      const im = geo.image;
      const id = `c${clip++}`;
      const full = imageRect(im, focusOf(p));
      const href = opt.imageUrl ? opt.imageUrl(p.portrait!) : `media:${p.portrait}`;
      const shape = im.round
        ? `<circle cx="${im.x + im.w / 2}" cy="${im.y + im.h / 2}" r="${im.w / 2}"/>`
        : `<rect x="${im.x}" y="${im.y}" width="${im.w}" height="${im.h}" rx="6"/>`;
      out.push(`<clipPath id="${id}">${shape}</clipPath>`);
      out.push(
        `<image href="${escapeXml(href)}" xlink:href="${escapeXml(href)}" x="${full.x}" y="${full.y}" width="${full.w}" height="${full.h}" clip-path="url(#${id})" preserveAspectRatio="xMidYMin slice"${photo === "gray" ? ' filter="url(#gray)"' : ""}/>`,
      );
    }
    if (n.nameMark) out.push(nameMarkSvg(n.w ?? BOX_W));
    const inkColor = n.nameMark ? PRINT_TONES.known.ink : n.ink;
    const ink = inkColor ? ` fill="${escapeXml(inkColor)}"` : "";
    const small = !!n.young;
    const style = `${n.bold ? ' font-weight="bold"' : ""}${n.italic ? ' font-style="italic"' : ""}`;
    lines.forEach((l, i) => {
      if (!l.text) return;
      const y = top + i * 16;
      out.push(
        l.bold
          ? `<text x="${tx}" y="${y}"${anchor} font-size="${small ? 12 : 14}" font-weight="bold"${n.italic ? ' font-style="italic"' : ""}${ink || ' fill="#1d2025"'}>${escapeXml(l.text)}</text>`
          : `<text x="${tx}" y="${y}"${anchor} font-size="${small ? 10.5 : 12}"${style}${ink || ' fill="#5f6670"'}>${escapeXml(l.text)}</text>`,
      );
    });
    for (const r of n.rows ?? []) out.push(rowSvg(r));
    if (n.dup) {
      // ztráta předků: stejné číslo a barva u všech boxů téže osoby
      out.push(
        `<g transform="translate(2 2)"><circle r="9" fill="${dupColor(n.dup)}" stroke="#ffffff" stroke-width="1.5"/><text y="3.5" text-anchor="middle" font-size="10" font-weight="bold" fill="#ffffff">${n.dup}</text></g>`,
      );
    }
    out.push(`</g>`);
  }
  out.push(`</g></svg>`);
  return out.join("\n");
}
