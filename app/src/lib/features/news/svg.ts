// Kreslení okna Co přibylo. Tatáž funkce kreslí obrazovku (barvy motivu) i obrázek a tisk
// (světlé barvy), takže uložený obrázek vypadá stejně jako okno.
import { cutToWidth, textWidth } from "$lib/boxStyle";
import { bySex, displayName } from "$lib/labels";
import { escapeXml } from "$lib/util";
import { factText } from "../evidence/evidence";
import { PRINT_TONES, ROW_BASE, ROW_CHECK, ROW_H, ROW_TEXT, type RowTone } from "../evidence/rows";
import { tx as evidenceTx } from "../evidence/texts";
import { PILL_H, type Box, type Caption, type Item, type NewsLayout } from "./layout";
import { tx } from "./texts";
import type { NewsFact, NewsNode } from "./types";

/** `plain`: jméno a roky v plné barvě; `evidence`: řádky N, O a Z jako „Co je doložené“. */
export type Look = "plain" | "evidence";
/** Plné barvy přehledu, stejné ve světlém i tmavém vzhledu. */
const SOLID = { fresh: "#36704f", gained: "#385d8e", root: "#83344a", ink: "#ffffff" };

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
const MAX_W = 176;
const clamp = (w: number) => Math.round(Math.min(MAX_W, Math.max(MIN_W, w)));
const rowWidth = (f: NewsFact) => textWidth(factText(f), false) + ROW_TEXT + ROW_CHECK + 3;

/** Rok s upřesněním: „okolo 1746“, „před 1856“. */
function year(f: NewsFact): string {
  if (f.state === "living" || f.state === "unknown") return "";
  const years = f.date.match(/\d{4}/g);
  if (!years) return "";
  if (years.length > 1 && years[0] !== years[1]) return `${years[0]}/${years[1]}`;
  return (f.date.match(/^[^\d]+/)?.[0] ?? "") + years[0];
}
/** Obec bez okresu a čísla domu. */
export const village = (f: NewsFact) => f.place.split(",")[0].replace(/\s+(č\.\s*p?\.?\s*)?\d+\S*$/, "").trim();

/** Druhý řádek boxu: roky života, a nejsou-li, obec. */
export function life(n: NewsNode): string {
  const [b, d] = [year(n.birth), year(n.death)];
  // „okolo“ se u druhého roku neopakuje, řádek by se nevešel
  if (b && d) return `${b}–${b.replace(/\d.*/, "") === d.replace(/\d.*/, "") ? d.replace(/^[^\d]+/, "") : d}`;
  if (b) return tx().born(bySex(n.person.sex, "m", "f") as "m" | "f", b);
  if (d) return tx().died(bySex(n.person.sex, "m", "f") as "m" | "f", d);
  return village(n.birth) || village(n.death);
}

export const sizeOf = (look: Look) => (i: Item): { w: number; h: number } => {
  const name = textWidth(displayName(i.node.person), true) + 2 * SIDE + 6;
  if (look === "plain" || !i.changed) return { w: Math.min(MAX_W, Math.max(112, Math.ceil(Math.max(name, textWidth(life(i.node), false) + 2 * SIDE + 4)))), h: 42 };
  return { w: clamp(Math.max(name, rowWidth(i.node.birth) + 2 * SIDE, rowWidth(i.node.death) + 2 * SIDE)), h: HEAD_H + 2 * ROW_STEP + 5 };
};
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

/** Štítek na horním okraji boxu, končí u `right`. */
function tag(right: number, text: string, color: string, ink: string, attr = "", tip = ""): string {
  const w = Math.round(textWidth(text, false) * 0.92 + 14);
  return `<g ${attr}>${rect(right - w, -13, w, 18, 9, `fill:${color};stroke:${ink};stroke-width:1.2`)}${label(right - w / 2, 0, text, 11.5, ink, { bold: true, middle: true })}${tip ? `<title>${escapeXml(tip)}</title>` : ""}</g>`;
}

function cutName(name: string, room: number): string {
  while (name.length > 1 && textWidth(name, true) > room) name = name.slice(0, -2) + "…";
  return name;
}

/** Celé údaje a co přibylo do bubliny. */
function tip(i: Item): string {
  const n = i.node;
  const letters = evidenceTx().letters;
  const line = (f: NewsFact, letter: string) => (f.state === "unknown" ? "" : `${letter} ${factText(f)}${f.gain ? ` (${tx().gains[f.gain]})` : ""}`);
  return [
    displayName(n.person),
    n.status === "new" ? tx().legend.new : n.status === "joined" ? tx().joinedTag : n.parent_verified ? tx().verifiedTag : "",
    line(n.birth, letters.birth),
    line(n.death, letters.death),
    n.through.length ? tx().twoWays(displayName(n.person), n.through) : "",
  ].filter(Boolean).join("\n");
}

function box(b: Box, look: Look, p: Palette): string {
  const i = b.item;
  const n = i.node;
  const isRoot = n.child === null;
  const fresh = n.status !== "known";
  const plain = look === "plain" || !i.changed;
  let fill = p.panel, stroke = p.line, ink = p.ink, second = p.muted, width = 1.2;
  if (isRoot) [fill, stroke, ink, second] = [SOLID.root, SOLID.root, SOLID.ink, SOLID.ink];
  else if (plain && fresh && n.unverified) [stroke, ink, second, width] = [p.fresh, p.fresh, p.fresh, 1.8];
  else if (plain && i.changed) [fill, stroke, ink, second] = fresh ? [SOLID.fresh, SOLID.fresh, SOLID.ink, SOLID.ink] : [SOLID.gained, SOLID.gained, SOLID.ink, SOLID.ink];
  else if (i.changed) [fill, stroke, width] = fresh ? [p.freshBg, p.fresh, 2.5] : [p.panel, p.gain, 1.8];
  const name = cutName(displayName(n.person), b.w - 2 * SIDE);
  const years = plain ? cutToWidth(life(n), b.w - 2 * SIDE) : "";
  const { fresh: more, gained } = i.hidden;
  const letters = evidenceTx().letters;
  return [
    `<g class="box" data-person="${i.id}" transform="translate(${b.x} ${b.y})">`,
    rect(0, 0, b.w, b.h, 7, `fill:${fill};stroke:${stroke};stroke-width:${width}${n.unverified ? ";stroke-dasharray:6 4" : ""}`),
    label(b.w / 2, plain ? (years ? 18.5 : 26) : 23, name, 14, ink, { bold: true, middle: true }),
    years ? label(b.w / 2, 34, years, 12, second, { middle: true }) : "",
    plain ? "" : row(n.birth, letters.birth, SIDE, HEAD_H, b.w - 2 * SIDE, p, n.status !== "new") + row(n.death, letters.death, SIDE, HEAD_H + ROW_STEP, b.w - 2 * SIDE, p, n.status !== "new"),
    `<title>${escapeXml(tip(i))}</title>`,
    n.through.length ? tag(20, `${n.through.length}×`, p.panel, p.muted) : "",
    more ? tag(b.w + 5, `+${more}`, p.panel, p.fresh, `data-unfold="${i.id}"`, tx().more(more)) : gained ? tag(b.w + 5, `+${gained}`, p.panel, p.gain, `data-unfold="${i.id}"`, tx().moreGained(gained)) : "",
    `</g>`,
  ].join("");
}

/** Co se kreslí: rozmístění, vzhled a popisky nad větvemi. */
export interface Drawing { layout: NewsLayout; look: Look; captions: Caption[] }

function tree({ layout: l, look, captions }: Drawing, p: Palette): string {
  const links = l.links.map((k) => `<path d="${k.d}" style="fill:none;stroke:${p.edge};stroke-width:1.8${k.unverified ? ";stroke-dasharray:5 4" : ""}"/>`);
  const pills = l.pills.map((k) => `<g class="pill">${rect(k.x, k.y, k.w, PILL_H, 5, `fill:${p.panel}`)}${row(k.fact, evidenceTx().letters.marriage, k.x, k.y, k.w, p)}</g>`);
  return [...links, ...pills, ...l.boxes.map((b) => box(b, look, p)), ...captions.map((c) => label(c.x, c.y, c.text, 14, p.fresh, { bold: true, middle: true }))].join("");
}
export const screenTree = (d: Drawing) => tree(d, SCREEN);
/** Místo nad stromem na popisek nejvyšší větve. */
export const CAPTION_ROOM = 32;

/** Které značky ve stromu opravdu jsou; ostatní legenda neukazuje. */
function used(l: NewsLayout) {
  const people = l.boxes.map((b) => b.item).filter((i) => i.node.child !== null);
  return {
    new: people.some(({ node: n }) => n.status !== "known" && !n.unverified),
    unverified: people.some(({ node: n }) => n.status !== "known" && n.unverified),
    gained: people.some((i) => i.node.status === "known" && i.changed),
    known: people.some((i) => !i.changed),
  };
}

/** Legenda v jednom až dvou řádcích: rámečky boxů a barvy řádků. */
function legend({ layout: l, look }: Drawing, p: Palette): { svg: string; width: number; height: number } {
  const on = used(l);
  const plain = look === "plain";
  const styles = {
    new: plain ? `fill:${SOLID.fresh}` : `fill:${p.freshBg};stroke:${p.fresh};stroke-width:2.2`,
    unverified: `fill:${plain ? p.panel : p.freshBg};stroke:${p.fresh};stroke-width:1.8;stroke-dasharray:4 3`,
    gained: plain ? `fill:${SOLID.gained}` : `fill:${p.panel};stroke:${p.gain};stroke-width:2.2`,
    known: `fill:${p.panel};stroke:${p.line};stroke-width:1.2`,
  };
  const frames = (["new", "unverified", "gained", "known"] as const).filter((k) => on[k]).map((k) => ({ style: styles[k], text: tx().legend[k] }));
  const e = evidenceTx();
  const tones = plain ? [] : (["record", "known", "unknown"] as const).map((k) => ({ style: `fill:${p.tones[k].fill}`, text: e[k] }));
  const letters = plain ? [] : (["birth", "marriage", "death"] as const).map((k) => ({ style: "", text: `${e.letters[k]} ${e.names[k]}` }));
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
export const screenLegend = (d: Drawing) => legend(d, SCREEN);

const PAD = 24;
const TITLE_H = 40;

/** Obrázek a tisk: souhrn, strom, poznámky a legenda. Rozměry jsou bez okrajů a nadpisu. */
export function newsImage(d: Drawing, summary: string, facts: string[]) {
  const l = d.layout;
  const key = legend(d, PRINT);
  const notes = [...facts, tx().onlyChanged];
  const width = Math.ceil(Math.max(l.width + 24, key.width, ...[summary, ...notes].map((s) => textWidth(s, false) * 1.1)));
  const top = 24 + CAPTION_ROOM;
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
      `<g transform="translate(${(width - l.width) / 2} ${top})">${tree(d, PRINT)}</g>`,
      `<g transform="translate(0 ${legendY})">${key.svg}</g>`,
      ...notes.map((s, i) => label(0, notesY + 10 + i * 18, s, 12, PRINT.muted)),
      `</g></svg>`,
    ].join("\n");
  };
  return { width, height, svg };
}
