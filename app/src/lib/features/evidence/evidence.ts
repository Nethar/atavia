// Volba „Co je doložené“ ve stromu (kromě vějíře): řádky N a Z v boxech a O u spojnice partnerů,
// obarvené podle toho, jestli je u údaje zápis, jen datum či místo, nebo nic.
import { invoke } from "@tauri-apps/api/core";
import type { BoxStyle, Fields } from "$lib/boxStyle";
import { cutToWidth, textWidth } from "$lib/boxStyle";
import type { TreeFont } from "$lib/features/tree-font/fonts.svelte";
import { eventLabel } from "$lib/labels";
import { BOX_W, type Edge, type Layout } from "$lib/treeLayout";
import { treeFile } from "$lib/readOnly.svelte";
import type { PersonRef } from "$lib/types";
import { t } from "$lib/i18n";
import { EXTRAS, ROW_CHECK, ROW_H, ROW_TEXT, type Extra, type FactRow } from "./rows";
import { tx } from "./texts";

export interface EvidenceFact {
  state: "record" | "known" | "unknown" | "living";
  event: number | null;
  kind: string;
  date: string;
  place: string;
  unverified: boolean;
  note: string;
  cited: number[];
}
interface PersonEvidence { id: number; locked: boolean; birth: EvidenceFact; death: EvidenceFact }
interface UnionEvidence { id: number; people: number[]; locked: boolean; marriage: EvidenceFact }

export interface Evidence {
  people: Map<number, PersonEvidence>;
  unions: Map<number, UnionEvidence>;
  /** Neověření rodiče: „dítě-rodič“. */
  unverified: Set<string>;
}

/** Co se stane po kliknutí na řádek. */
export interface FactTarget {
  people: number[];
  locked: boolean;
  fact: EvidenceFact;
  /** U svatby svazek, jehož okno klik otevře. */
  family?: number;
  /** U narození a úmrtí události, na kterých se okno událostí otevře rozbalené. */
  kinds?: string[];
}

export const emptyEvidence = (): Evidence => ({ people: new Map(), unions: new Map(), unverified: new Set() });

export async function loadEvidence(people: number[], unions: number[]): Promise<Evidence> {
  const e = await invoke<{ people: PersonEvidence[]; unions: UnionEvidence[]; unverified_parents: [number, number][] }>("evidence", { people, unions });
  return {
    people: new Map(e.people.map((p) => [p.id, p])),
    unions: new Map(e.unions.map((u) => [u.id, u])),
    unverified: new Set(e.unverified_parents.map(([child, parent]) => `${child}-${parent}`)),
  };
}

/** Výška části boxu se jménem a celého boxu se dvěma řádky. */
const HEAD_H = 45;
const BOX_H = 98;
const ROW_GAP = 24;
/** Řádek s bydlištěm nebo povoláním. */
const EXTRA_GAP = 17;
/** Okraje řádku v boxu: vlevo za pruhem pohlaví, vpravo. */
const LEFT = 10;
const RIGHT = 7;
/** Mezera mezi řádkem O a boxy partnerů. */
const PILL_GAP = 7;
/** Mezera mezi partnery ve stromu na šířku: řádek O je mezi nimi. */
const UNION_GAP = ROW_H + 10;
/** Okraje řádku O mezi osobou a partnerem pod ní. */
const BELOW_GAP = 18;
/** Dlouhá místa box neroztáhnou, celá jsou v bublině. */
const MIN_W = 118;
const MAX_W = 200;

/** Vzhled boxů pro tuto volbu: jen jméno, údaje jsou v barevných řádcích. */
export function evidenceStyle(style: BoxStyle): BoxStyle {
  return { ...style, lines: [{ text: "{jméno}" }, { text: "{příjmení}", bold: true }], photo: "none", portraitTop: false, wedding: [], youngDead: undefined };
}

/** Zapnuté údaje navíc, které osoba má vyplněné. */
export interface Extras {
  shown: Extra[];
  /** Načtené údaje osob (`box_details`), bydliště a povolání jsou v nich hlavní (★), jinak první. */
  fields: Map<number, Fields>;
  /** Písmo stromu. */
  font?: TreeFont;
}
const extrasOf = (x: Extras, id: number) => EXTRAS.filter((k) => x.shown.includes(k) && x.fields.get(id)?.[k]).map((kind) => ({ kind, text: x.fields.get(id)![kind] }));
/** U bydliště stačí obec, zbytek je v bublině. */
const extraText = (e: { kind: Extra; text: string }) => (e.kind === "residence" ? e.text.split(",")[0].trim() || e.text : e.text);

/**
 * Boxy jsou všechny stejně vysoké: podle osoby, která má údajů navíc nejvíc. `below` = partner pod
 * osobou: řádek O je v mezeře mezi nimi, ta je na šířku tak široká jako nejdelší řádek.
 */
export function evidenceGeometry(horizontal: boolean, below: boolean, people: PersonRef[], e: Evidence, x: Extras) {
  const rowW = Math.max(pillWidth(NOTHING, x.font), ...[...e.unions.values()].map((u) => pillWidth(u.marriage, x.font)));
  return {
    boxH: BOX_H + EXTRA_GAP * people.reduce((most, p) => Math.max(most, extrasOf(x, p.id).length), 0),
    unionGap: below ? (horizontal ? rowW : ROW_H) + BELOW_GAP : horizontal ? UNION_GAP : undefined,
    rowW,
  };
}

/** Události, které řádek dokládají. */
const SHOWN = { birth: ["birth", "baptism"], death: ["death", "burial"] };

/** Text řádku: datum a místo bez okresu a země. */
export function factText(f: EvidenceFact): string {
  if (f.state === "living") return tx().living;
  if (f.state === "unknown") return tx().unknown;
  const text = [f.date, f.place.split(",")[0].trim()].filter(Boolean).join(" ") || tx().noDate;
  const other = f.kind === "baptism" ? tx().baptism : f.kind === "burial" ? tx().burial : "";
  return other ? `${other} ${text}` : text;
}

/** Uzamčená osoba (partner) nebo rodokmen jen pro čtení: klik nic neupravuje. */
const isLocked = (e: { locked: boolean }) => e.locked || treeFile.readOnly;

function factTip(f: EvidenceFact, name: "birth" | "marriage" | "death", locked: boolean): string {
  const head = [`${eventLabel(f.kind || name)}:`, f.date, f.place].filter(Boolean).join(" ");
  // uzamčené údaje se neupravují: klik otevře zápis, a není-li, kartu osoby
  const action = f.state === "living" ? "" : !locked ? (name === "marriage" ? tx().openUnion : tx().openEvents) : f.cited.length ? tx().recordTip : tx().openCard;
  return [f.state === "unknown" ? "" : head, f.unverified ? tx().unverifiedTip : "", f.note ? tx().verify(f.note) : "", action].filter(Boolean).join("\n");
}

const rowWidth = (text: string, font?: TreeFont) => textWidth(text, false, font) + ROW_TEXT + ROW_CHECK + 3;

const pillWidth = (f: EvidenceFact, font?: TreeFont) => Math.round(Math.min(MAX_W, Math.max(MIN_W, rowWidth(factText(f), font))));

/** Šířky boxů podle jména (`names`) a řádků s údaji. */
export function evidenceWidths(people: PersonRef[], e: Evidence, names: Map<number, number> | undefined, x: Extras): Map<number, number> | undefined {
  if (!names) return undefined;
  return new Map(
    people.map((p) => {
      const ev = e.people.get(p.id);
      const rows = ev ? Math.max(rowWidth(factText(ev.birth), x.font), rowWidth(factText(ev.death), x.font), ...extrasOf(x, p.id).map((e) => textWidth(extraText(e), false, x.font) + ROW_TEXT + 3)) + LEFT + RIGHT : 0;
      return [p.id, Math.round(Math.max(MIN_W, names.get(p.id) ?? 0, Math.min(MAX_W, rows)))];
    }),
  );
}

const NOTHING: EvidenceFact = { state: "unknown", event: null, kind: "", date: "", place: "", unverified: false, note: "", cited: [] };

function row(key: string, name: "birth" | "marriage" | "death", f: EvidenceFact, locked: boolean, at: { x: number; y: number; w: number }, font?: TreeFont, active = true): FactRow {
  const living = f.state === "living";
  const room = at.w - ROW_TEXT - (f.state === "record" ? ROW_CHECK : 6);
  return {
    key,
    ...at,
    tone: f.state === "living" ? "plain" : f.state,
    letter: living ? "" : tx().letters[name],
    text: cutToWidth(factText(f), room, font),
    ...(active && !living ? { tip: factTip(f, name, locked) } : {}),
  };
}

/** Řádek O: na výšku pod partnery na čáře k dětem, na šířku v mezeře mezi nimi, jinak kde určí rozvržení. */
function pill(layout: Layout, edge: Edge, e: Evidence, font?: TreeFont): FactRow | null {
  if (edge.couple === undefined || !edge.mid) return null;
  const u = edge.couple === null ? undefined : e.unions.get(edge.couple);
  // než se údaje načtou, řádek se neukáže
  if (edge.couple !== null && !u) return null;
  const f = u?.marriage ?? NOTHING;
  const w = Math.min(edge.row?.max ?? MAX_W, pillWidth(f, font));
  const [mx, my] = edge.mid;
  const half = (layout.boxH ?? BOX_H) / 2;
  const y = edge.row ? edge.row.at[1] - ROW_H / 2 : layout.orientation === "horizontal" ? my - ROW_H / 2 : layout.flipped ? my - half - PILL_GAP - ROW_H : my + half + PILL_GAP;
  return row(`O${edge.key}`, "marriage", f, !!u && isLocked(u), { x: (edge.row?.at[0] ?? mx) - w / 2, y, w }, font, !!u);
}

/** Doplní do rozvržení barevné řádky a legendu; `targets` je, co který řádek otevře. */
export function withEvidence(layout: Layout, e: Evidence, x: Extras): { layout: Layout; targets: Map<string, FactTarget> } {
  const targets = new Map<string, FactTarget>();
  const inBox = (w: number, i: number) => ({ x: LEFT, y: HEAD_H + i * ROW_GAP, w: w - LEFT - RIGHT });
  const nodes = layout.nodes.map((n) => {
    const ev = e.people.get(n.person.id);
    const w = n.w ?? layout.boxW ?? BOX_W;
    const rows: FactRow[] = ev
      ? (["birth", "death"] as const).map((name, i) => {
          const r = row(`${name}${n.key}`, name, ev[name], isLocked(ev), inBox(w, i), x.font);
          if (r.tip) targets.set(r.key, { people: [n.person.id], locked: isLocked(ev), fact: ev[name], kinds: SHOWN[name] });
          return r;
        })
      : [];
    extrasOf(x, n.person.id).forEach((e, i) => {
      const at = inBox(w, 2);
      rows.push({
        key: `${e.kind}${n.key}`,
        ...at,
        y: at.y - 4 + i * EXTRA_GAP,
        tone: "plain",
        letter: "",
        text: cutToWidth(extraText(e), at.w - ROW_TEXT, x.font),
        extra: { kind: e.kind, hint: `${t().boxTokens[e.kind]}: ${e.text}` },
      });
    });
    const unsure = n.child !== undefined && e.unverified.has(`${n.child}-${n.person.id}`);
    return { ...n, rows, headH: HEAD_H, ...(unsure ? { nameMark: tx().unverifiedParent[n.person.sex === "Male" ? "father" : n.person.sex === "Female" ? "mother" : "parent"] } : {}) };
  });
  const pills = layout.edges.flatMap((edge) => {
    const r = pill(layout, edge, e, x.font);
    const u = edge.couple ? e.unions.get(edge.couple) : undefined;
    if (r?.tip && u) targets.set(r.key, { people: u.people, locked: isLocked(u), fact: u.marriage, family: u.id });
    return r ? [r] : [];
  });
  // řádky pod poslední generací sahají za boxy
  const minX = Math.min(layout.minX, ...pills.map((r) => r.x));
  const minY = Math.min(layout.minY, ...pills.map((r) => r.y));
  const width = Math.max(layout.minX + layout.width, ...pills.map((r) => r.x + r.w)) - minX;
  const height = Math.max(layout.minY + layout.height, ...pills.map((r) => r.y + ROW_H)) - minY;
  const blanks = layout.blanks?.map((b) => b.unknown || b.partner ? b : ({ ...b, rows: (["birth", "death"] as const).map((name, i) => row(`${name}${b.key}`, name, NOTHING, false, inBox(b.w, i), x.font, false)) }));
  return { layout: { ...layout, minX, minY, width, height, nodes, pills, legend: { extras: EXTRAS.filter((k) => x.shown.includes(k)), unverified: nodes.some((n) => n.nameMark) }, ...(blanks ? { blanks } : {}) }, targets };
}
