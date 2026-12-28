// Kreslení okna Co přibylo. Tatáž funkce kreslí obrazovku (barvy motivu) i obrázek a tisk
// (světlé barvy), takže uložený obrázek vypadá stejně jako okno.
import { cutToWidth, textWidth } from "$lib/boxStyle";
import { displayName, headYears } from "$lib/labels";
import { escapeXml } from "$lib/util";
import { factText } from "../evidence/evidence";
import { PRINT_TONES, ROW_BASE, ROW_CHECK, ROW_H, ROW_TEXT, type RowTone } from "../evidence/rows";
import { tx as evidenceTx } from "../evidence/texts";
import { PILL_H, type Box, type Item, type NewsLayout } from "./layout";
import { tx } from "./texts";
import type { NewsFact } from "./types";

interface Palette {
  panel: string; ink: string; muted: string; line: string; edge: string;
  /** Nový předek, nový údaj, výchozí osoba. */
  fresh: string; freshBg: string; gain: string; root: string; rootInk: string;
  tones: Record<RowTone, { fill: string; ink: string }>;
}
const SCREEN: Palette = {
  panel: "var(--panel)", ink: "var(--ink)", muted: "var(--muted)", line: "var(--border-strong)", edge: "var(--edge)",
  fresh: "var(--ok)", freshBg: "var(--ok-bg)", gain: "var(--accent)", root: "var(--accent)", rootInk: "var(--accent-ink)",
  tones: {
    record: { fill: "var(--record)", ink: "var(--record-ink)" },
    known: { fill: "var(--known)", ink: "var(--known-ink)" },
    unknown: { fill: "var(--nothing)", ink: "var(--nothing-ink)" },
    plain: { fill: "none", ink: "var(--muted)" },
  },
};
const PRINT: Palette = {
  panel: "#ffffff", ink: "#1d2025", muted: "#5f6670", line: "#c9d0db", edge: "#a5adba",
  fresh: "#1a7f37", freshBg: "#e8f5ec", gain: "#2f66d8", root: "#2f66d8", rootInk: "#ffffff",
  tones: PRINT_TONES,
};

const HEAD_H = 34;
const ROW_STEP = 24;
const SIDE = 9;
const MIN_W = 130;
const MAX_W = 220;
const clamp = (w: number) => Math.round(Math.min(MAX_W, Math.max(MIN_W, w)));
const rowWidth = (f: NewsFact) => textWidth(factText(f), false) + ROW_TEXT + ROW_CHECK + 3;

export function sizeOf(i: Item): { w: number; h: number } {
  if (i.kind !== "person") return { w: clamp(textWidth(i.kind === "fold" ? tx().fold(i.count) : tx().more(i.count), false) + 28), h: 26 };
  const name = textWidth(displayName(i.node.person), true) + 2 * SIDE + 6;
  if (!i.detail) return { w: clamp(name), h: 38 };
  return { w: clamp(Math.max(name, rowWidth(i.node.birth) + 2 * SIDE, rowWidth(i.node.death) + 2 * SIDE)), h: HEAD_H + 2 * ROW_STEP + 5 };
}
export const pillWidth = (f: NewsFact) => clamp(rowWidth(f));

const rect = (x: number, y: number, w: number, h: number, r: number, style: string) =>
  `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" style="${style}"/>`;
function label(x: number, y: number, s: string, size: number, fill: string, o: { bold?: boolean; middle?: boolean } = {}): string {
  return `<text x="${x}" y="${y}" font-size="${size}"${o.bold ? ' font-weight="bold"' : ""}${o.middle ? ' text-anchor="middle"' : ""} style="fill:${fill}">${escapeXml(s)}</text>`;
}

/** Barevný řádek údaje; nový údaj má silný okraj (`mark`), u nového člověka je nové všechno. */
function row(f: NewsFact, letter: string, x: number, y: number, w: number, p: Palette, mark = true): string {
  const tone: RowTone = f.state === "living" ? "plain" : f.state;
  const { fill, ink } = p.tones[tone];
  const room = w - ROW_TEXT - (tone === "record" ? ROW_CHECK : 6);
  return [
    `<g transform="translate(${x} ${y})">`,
    tone === "plain" ? "" : rect(0, 0, w, ROW_H, 5, `fill:${fill}`),
    f.gain && mark ? rect(-1.5, -1.5, w + 3, ROW_H + 3, 6.5, `fill:none;stroke:${p.gain};stroke-width:2.5`) : "",
    tone === "plain" ? "" : label(7, ROW_BASE, letter, 11.5, ink, { bold: true }),
    label(ROW_TEXT, ROW_BASE, cutToWidth(factText(f), room), 11.5, ink),
    tone === "record" ? `<path d="M${w - 15} 10.5l3 3l5.5 -7" style="fill:none;stroke:${ink};stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round"/>` : "",
    f.gain ? `<title>${escapeXml(tx().gainTip(f.gain))}</title>` : "",
    `</g>`,
  ].join("");
}

/** Štítek na horním okraji boxu. */
function tag(b: Box, text: string, color: string, p: Palette): string {
  const w = Math.round(textWidth(text, false) * 0.88 + 12);
  return rect(b.w - w - 8, -9, w, 16, 8, `fill:${color}`) + label(b.w - 8 - w / 2, 2.8, text, 10.5, p.panel, { bold: true, middle: true });
}

function cutName(name: string, room: number): string {
  while (name.length > 1 && textWidth(name, true) > room) name = name.slice(0, -2) + "…";
  return name;
}

function box(b: Box, p: Palette): string {
  const i = b.item;
  const open = (attr: string) => `<g class="box" ${attr} transform="translate(${b.x} ${b.y})">`;
  if (i.kind !== "person") {
    const color = i.kind === "more" ? p.fresh : p.muted;
    const text = i.kind === "fold" ? tx().fold(i.count) : tx().more(i.count);
    return `${open(`data-unfold="${i.id}"`)}${rect(0, 0, b.w, b.h, 13, `fill:${p.panel};stroke:${color};stroke-width:1.2;stroke-dasharray:2 4`)}${label(b.w / 2, 17.2, text, 12, color, { middle: true })}<title>${escapeXml(tx().unfold)}</title></g>`;
  }
  const n = i.node;
  const isRoot = n.child === null;
  const fresh = n.status !== "known";
  const color = fresh ? p.fresh : i.detail ? p.gain : p.line;
  const fill = isRoot ? p.root : fresh ? p.freshBg : p.panel;
  const ink = isRoot ? p.rootInk : p.ink;
  const years = headYears(n.person).replace(/[()]/g, "");
  const name = cutName(displayName(n.person), b.w - 2 * SIDE);
  const dash = n.unverified ? ";stroke-dasharray:6 4" : "";
  const letters = evidenceTx().letters;
  return [
    open(`data-person="${n.person.id}"`),
    rect(0, 0, b.w, b.h, 9, `fill:${fill};stroke:${isRoot ? p.root : color};stroke-width:${fresh ? 2.5 : i.detail ? 1.8 : 1.2}${dash}`),
    i.detail || !years ? label(b.w / 2, i.detail ? 23 : 24, name, 14, ink, { bold: true, middle: true }) : label(b.w / 2, 16.5, name, 14, ink, { bold: true, middle: true }) + label(b.w / 2, 31, years, 12, isRoot ? p.rootInk : p.muted, { middle: true }),
    i.detail ? row(n.birth, letters.birth, SIDE, HEAD_H, b.w - 2 * SIDE, p, n.status !== "new") + row(n.death, letters.death, SIDE, HEAD_H + ROW_STEP, b.w - 2 * SIDE, p, n.status !== "new") : "",
    fresh && !isRoot ? tag(b, n.status === "new" ? tx().newTag : tx().joinedTag, p.fresh, p) : n.parent_verified ? tag(b, tx().verifiedTag, p.gain, p) : "",
    n.through.length ? rect(-10, -9, 28, 16, 8, `fill:${p.muted}`) + label(4, 2.8, `${n.through.length}×`, 10.5, p.panel, { bold: true, middle: true }) : "",
    `<title>${escapeXml([displayName(n.person), n.through.length ? tx().twoWays(displayName(n.person), n.through) : ""].filter(Boolean).join("\n"))}</title>`,
    `</g>`,
  ].join("");
}

function tree(l: NewsLayout, p: Palette): string {
  const links = l.links.map((k) => `<path d="${k.d}" style="fill:none;stroke:${p.edge};stroke-width:1.8${k.unverified ? ";stroke-dasharray:5 4" : ""}"/>`);
  const pills = l.pills.map((k) => `<g class="pill">${rect(k.x, k.y, k.w, PILL_H, 5, `fill:${p.panel}`)}${row(k.fact, evidenceTx().letters.marriage, k.x, k.y, k.w, p)}</g>`);
  return [...links, ...pills, ...l.boxes.map((b) => box(b, p))].join("");
}
export const screenTree = (l: NewsLayout) => tree(l, SCREEN);

/** Které značky ve stromu opravdu jsou; ostatní legenda neukazuje. */
function used(l: NewsLayout) {
  const people = l.boxes.flatMap((b) => (b.item.kind === "person" && b.item.node.child !== null ? [{ n: b.item.node, detail: b.item.detail }] : []));
  return {
    new: people.some(({ n }) => n.status !== "known" && !n.unverified),
    unverified: people.some(({ n }) => n.status !== "known" && n.unverified),
    gained: people.some(({ n, detail }) => n.status === "known" && detail),
    known: people.some(({ detail }) => !detail),
  };
}

/** Legenda v jednom až dvou řádcích: rámečky boxů a barvy řádků. */
function legend(l: NewsLayout, p: Palette): { svg: string; width: number; height: number } {
  const on = used(l);
  const frames = (["new", "unverified", "gained", "known"] as const).filter((k) => on[k]).map((k) => {
    const color = k === "gained" ? p.gain : k === "known" ? p.line : p.fresh;
    const style = `fill:${k === "new" || k === "unverified" ? p.freshBg : p.panel};stroke:${color};stroke-width:${k === "known" ? 1.2 : 2.2}${k === "unverified" ? ";stroke-dasharray:4 3" : ""}`;
    return { style, text: tx().legend[k] };
  });
  const e = evidenceTx();
  const tones = (["record", "known", "unknown"] as const).map((k) => ({ style: `fill:${p.tones[k].fill}`, text: e[k] }));
  const letters = (["birth", "marriage", "death"] as const).map((k) => ({ style: "", text: `${e.letters[k]} ${e.names[k]}` }));
  let width = 0;
  const lines = [frames, [...tones, ...letters]].filter((r) => r.length).map((items, i) => {
    let x = 2;
    const out = items.map((it) => {
      const at = x;
      const indent = it.style ? 32 : 0;
      x += indent + textWidth(it.text, false) + 18;
      return (it.style ? rect(at, i * 24 + 2, 25, 16, 4, it.style) : "") + label(at + indent, i * 24 + 14.5, it.text, 12, it.style ? p.ink : p.muted);
    });
    width = Math.max(width, x);
    return out.join("");
  });
  return { svg: lines.join(""), width: Math.ceil(width), height: lines.length * 24 };
}
export const screenLegend = (l: NewsLayout) => legend(l, SCREEN);

const PAD = 24;
const TITLE_H = 40;

/** Obrázek a tisk: souhrn, strom, poznámky a legenda. Rozměry jsou bez okrajů a nadpisu. */
export function newsImage(l: NewsLayout, summary: string) {
  const key = legend(l, PRINT);
  const notes = [
    ...l.boxes.flatMap((b) => (b.item.kind === "person" && b.item.node.through.length ? [tx().twoWays(displayName(b.item.node.person), b.item.node.through)] : [])),
    tx().onlyChanged,
  ];
  const width = Math.ceil(Math.max(l.width + 24, key.width, ...[summary, ...notes].map((s) => textWidth(s, false) * 1.1)));
  const top = 40;
  const legendY = top + l.height + 28;
  const notesY = legendY + key.height + 16;
  const height = Math.ceil(notesY + notes.length * 18);
  const svg = ({ title }: { title: string }) => {
    const w = width + 2 * PAD;
    const h = height + 2 * PAD + (title ? TITLE_H : 0);
    return [
      `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" font-family="Noto Sans">`,
      `<rect width="${w}" height="${h}" fill="#ffffff"/>`,
      title ? label(w / 2, PAD + 18, title, 22, PRINT.ink, { bold: true, middle: true }) : "",
      `<g transform="translate(${PAD} ${PAD + (title ? TITLE_H : 0)})">`,
      label(width / 2, 8, summary, 13, PRINT.muted, { middle: true }),
      `<g transform="translate(${(width - l.width) / 2} ${top})">${tree(l, PRINT)}</g>`,
      `<g transform="translate(0 ${legendY})">${key.svg}</g>`,
      ...notes.map((s, i) => label(0, notesY + 10 + i * 18, s, 12, PRINT.muted)),
      `</g></svg>`,
    ].join("\n");
  };
  return { width, height, svg };
}
