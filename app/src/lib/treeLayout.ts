// Rozvržení stromu: předci nad osobou (otec vlevo, matka vpravo, uspořádání podle `Ancestry`),
// potomci pod ní (partneři vedle osoby, děti pod svazkem), sourozenci
// v řádku s osobou. U agnátního a kognátního vývodu jen jedna linie předků.
//
// Strom na šířku se počítá stejně, jen se osy prohodí: generace jdou zleva
// doprava a osoby jedné generace pod sebou. Rozvržení proto pracuje
// v „logických“ souřadnicích: u = poloha v generaci (šířka), v = hloubka
// (generace); do souřadnic plochy (x, y) je převádí `Frame`.
import type { TreeFont } from "./features/tree-font/fonts.svelte";
import type { FactRow, LegendParts } from "./features/evidence/rows";
import type { PersonRef, TreeFamily, TreeGraph } from "./types";
import { childBars } from "./tree/childBars";
import { groupShifts, NEAR, snapStart, wantedShift, type ChildLine, type KidRow } from "./tree/straightLine";
import { shownYear } from "./util";

export const BOX_W = 176;
export const BOX_H = 66;
const GAP_X = 18;
const GAP_Y = 64;
/** Mezery stromu na šířku (osoby pod sebou, generace vedle sebe). */
const GAP_H_BREADTH = 12;
const GAP_H_DEPTH = 56;

export interface NodeBox {
  key: string;
  person: PersonRef;
  x: number;
  y: number;
  root: boolean;
  /** Má rodiče v rodokmenu (zobrazené, sbalené nebo mimo výřez). */
  hasParents: boolean;
  /** Má potomky nebo partnery (zobrazené, sbalené nebo mimo výřez). */
  hasChildren: boolean;
  parentsShown: boolean;
  childrenShown: boolean;
  /** Box v části předků (nad výchozí osobou). */
  ancestor?: boolean;
  /** Partner potomka (jen vedle svazku, bez vlastních větví). */
  partner?: boolean;
  /** Barva pozadí boxu (uložená zobrazení). */
  color?: string;
  /** Barva rámečku a písma, tučné písmo a kurzíva celého boxu (uložená zobrazení). */
  border?: string;
  ink?: string;
  bold?: boolean;
  italic?: boolean;
  /** Řádky textu podle šablony boxu (bez nich jméno a roky). */
  lines?: { text: string; bold?: boolean }[];
  /** Vlastní šířka boxu (proměnná šířka boxů), jinak `Layout.boxW`. */
  w?: number;
  /**
   * Ztráta předků: osoba je ve stromu víckrát (číslo skupiny od 1, stejné u všech
   * jejích boxů, podle něj i barva značky).
   */
  dup?: number;
  /** Další výskyt téže osoby: její předci jsou jen u prvního boxu se stejným `dup`. */
  repeat?: boolean;
  /** Dítě zemřelé v útlém věku (Vzhled boxů): menší písmo a šedý rámeček. */
  young?: boolean;
  /** Přímý předek domovské osoby (Vzhled boxů): barevný rámeček a podklad jako na kartě. */
  homeAncestor?: boolean;
  /** Generace vůči výchozí osobě (0 = její generace, záporné předci, kladné potomci). */
  gen?: number;
  /** Box liché generace při střídání pozadí podle generace (Vzhled boxů). */
  alt?: boolean;
  /** Vlastní barva pozadí generace (Vzhled boxů), ve tmavém motivu ztlumená. */
  genFill?: string;
  /** Dítě, nad kterým box předka stojí (předek může být ve stromu víckrát, pokaždé přes jiné dítě). */
  child?: number;
  /** Žlutě podbarvené jméno a jeho důvod do bubliny (neověřený otec nebo matka, Co je doložené). */
  nameMark?: string;
  /** Barevné řádky pod jménem (Co je doložené) a výška části boxu, kterou má jméno. */
  rows?: FactRow[];
  headH?: number;
}

/** Klíč v `widths` se šířkou rámečků „otec neznámý“. */
export const UNKNOWN_FATHER = -1;
/** Klíč v `widths` se šířkou rámečků „partner neznámý“. */
export const UNKNOWN_PARTNER = 0;

/**
 * Prázdné místo pro neznámého předka (volba „Místo i pro neznámé předky“): rámeček
 * na vpisování rukou, nebo rámeček „otec neznámý“ (`unknown`). `sex` je pohlaví místa (otec, matka), podle něj barva proužku.
 */
export interface BlankBox {
  key: string;
  x: number;
  y: number;
  w: number;
  sex: "Male" | "Female";
  /** Generace vůči výchozí osobě (záporná). */
  gen: number;
  /** Otec je zapsaný jako neznámý: větev tu končí a kreslí se to vždy, i bez volby. */
  unknown?: boolean;
  /** U neznámého otce osoba, ke které od něj vede čára: matka, a není-li zapsaná, dítě. */
  link?: number;
  /** Číslo zástupné osoby: stejné u téhož otce nakresleného víckrát. */
  father?: number;
  rows?: FactRow[];
  /** Svazek bez zapsaného partnera: rámeček „partner neznámý“ na jeho místě. */
  partner?: boolean;
}

export interface Edge {
  key: string;
  d: string;
  /** Spojnice partnerů (svazek), jinak rodič – dítě. */
  union?: boolean;
  /** Přerušování čáry podle druhu svazku (`unionDash`), bez něj plná. */
  dash?: string;
  /** Spojnice partnerů, od kterých vede k dítěti čára od každého zvlášť (jde ji vynechat). */
  spare?: boolean;
  /** Svazek, ke kterému spojnice patří (pro údaje o svatbě). */
  family?: number;
  /** Svazek pro řádek o svatbě, i když je jeden z partnerů neznámý; null = prázdné místo pro oba. */
  couple?: number | null;
  /** Střed řádku o svatbě a jeho největší šířka, není-li pod středem spojnice (víc svazků, partner pod osobou). */
  row?: { at: [number, number]; max?: number };
  /** Střed spojnice partnerů (místo pro údaje o svatbě). */
  mid?: [number, number];
  /** Popisek svatby (řádky). */
  label?: string[];
  /** Úchyt pro ruční posun zlomu čáry (jen uložená zobrazení, viz viewLayout.ts). */
  bend?: BendHandle;
  /** Ručně přidaná čára zobrazení (její klíč); kreslí se plnou čarou ve vlastní barvě. */
  line?: string;
  color?: string;
  /**
   * Pořadí svazku osoby s více svazky (1., 2. …): číslo se ukáže v kroužku na spojnici
   * (v bodě `mid`) a spojnice svazku i čáry k jeho dětem mají barvu `unionColor(n)`.
   */
  badge?: number;
  /** Barva čáry svazku nebo čar k dětem (u osoby s více svazky). */
  tone?: string;
  /**
   * Spojnice svazku vede do hloubky (partner pod osobou), ne vedle osoby: popisek svatby
   * se píše přes ni jako u stromu na šířku (na šířku naopak nad a pod ni).
   */
  depthwise?: boolean;
  /**
   * Směr od spojnice pod boxy zpět k nim: popisek svatby se píše celý do mezery mezi boxy,
   * na druhé straně by ležel přes čáry k dětem.
   */
  inward?: [number, number];
}

/** Poloměr kroužku s číslem svazku. */
export const BADGE_R = 8;

/** Barvy svazků osoby s více svazky (1. modrá, 2. oranžová, 3. zelená …). */
const UNION_COLORS = ["#2b7bb9", "#c8702a", "#3a9a5b", "#8a5cc2", "#c0444b", "#1f9a9a"];
export function unionColor(n: number): string {
  return UNION_COLORS[(n - 1) % UNION_COLORS.length];
}

/**
 * Čára mezi partnery podle druhu svazku, jak je v rodokmenech zvykem: manželé plná,
 * nesezdaní partneři čárkovaná, rozvedení čerchovaná. Vrací `stroke-dasharray`, u plné nic.
 */
export function unionDash(kind: string | undefined): { dash?: string } {
  if (kind === "partners") return { dash: "4 3" };
  if (kind === "divorced") return { dash: "7 3 1.5 3" };
  return {};
}

/** Svazky osoby v pořadí jako na její kartě (1., 2. …). */
export function inUnionOrder(families: TreeFamily[], person: number): TreeFamily[] {
  const pos = (f: TreeFamily) => (f.partner1 === person ? f.position1 : f.position2);
  return [...families].sort((a, b) => pos(a) - pos(b) || a.id - b.id);
}

/**
 * Spojnice ke vzdálenějšímu partnerovi (3. a dalšímu) vede pod boxy: jak hluboko pod nimi
 * a jak daleko od středu boxu osoby začíná. Ke vzdálenějšímu partnerovi začíná blíž středu
 * a vede hlouběji, takže se spojnice navzájem nekříží.
 */
export function farUnionLine(n: number, box: number, gap: number): { drop: number; start: number } {
  const k = Math.max(1, n - 2);
  return { drop: Math.min(8 * k, gap / 2 - 6), start: Math.max(0, 4 - k) * Math.min(14, box / 8) };
}

/**
 * Úchyt zlomu pravoúhlé čáry. `axis` říká, kterým směrem se táhne; hodnota se
 * z polohy ukazatele spočítá přes `a` a `b` (viz bendValue ve viewLayout.ts).
 */
export interface BendHandle {
  key: string;
  x: number;
  y: number;
  axis: "x" | "y";
  a: number;
  b: number;
}

/** Komentář (poznámka) na ploše uloženého zobrazení. */
export interface LayoutComment {
  key: string;
  x: number;
  y: number;
  w: number;
  h: number;
  lines: string[];
  color?: string;
}

export type Orientation = "vertical" | "horizontal";
/** Spojnice rodičů a dětí: pravoúhlé (kolmé), nebo šikmé. */
export type Connectors = "square" | "slanted";

export interface Layout {
  nodes: NodeBox[];
  edges: Edge[];
  comments?: LayoutComment[];
  /** Prázdná místa pro neznámé předky. */
  blanks?: BlankBox[];
  /** Barevné řádky u spojnic rodičů a legenda k nim (Co je doložené). */
  pills?: FactRow[];
  legend?: LegendParts;
  width: number;
  height: number;
  minX: number;
  minY: number;
  /** Odkud vedou čáry od rodičů k dětem (jen Moje stromy, pro přichycení taženého boxu). */
  childLines?: ChildLine[];
  /** Rozměry boxu osoby (výchozí BOX_W × BOX_H). */
  boxW?: number;
  boxH?: number;
  orientation?: Orientation;
  /** Starší generace vpravo (na šířku) nebo dole (na výšku). */
  flipped?: boolean;
  /** Portréty v boxech: barevně (výchozí), černobíle, nebo bez. */
  photo?: "color" | "gray" | "none";
  /** Portrét nad řádky s údaji (viz boxStyle). */
  portraitTop?: boolean;
  /** Vybraný tvar portrétu (chybí = podle umístění, viz boxStyle). */
  portraitShape?: "round" | "square";
  /** Písmo stromu (chybí = běžné). */
  font?: TreeFont;
}

export type TreeLine = "all" | "agnatic" | "cognatic";

export interface Geometry {
  orientation?: Orientation;
  connectors?: Connectors;
  /** Obrácený směr generací: starší vpravo (na šířku) nebo dole (na výšku). */
  flip?: boolean;
  boxW?: number;
  boxH?: number;
  /** Mezera mezi partnery (kvůli údajům o svatbě); výchozí stejná jako mezi sourozenci. */
  unionGap?: number;
  /**
   * Proměnná šířka boxů: šířka boxu každé osoby podle jejích údajů. Strom na výšku
   * ji použije u každého boxu zvlášť, strom na šířku má všechny boxy široké jako
   * ten nejširší (sloupce generací musí lícovat).
   */
  widths?: Map<number, number>;
  /**
   * U spojnic partnerů jsou barevné řádky o svatbě (Co je doložené): největší šířka řádku.
   * Rozvržení jim nechá místo a určí, kde stojí (`Edge.row`).
   */
  rowW?: number;
  /** O kolik je mezera mezi generacemi větší (viz `withRowRoom`). */
  moreDepth?: number;
  /** Posun celého rozvržení (v generaci, do hloubky): větev, která je částí jiného stromu. */
  origin?: [number, number];
}

/**
 * Uspořádání předků:
 * - `couples`: partneři stojí vedle sebe, dítě je pod svou větví, ale ne vždy pod středem rodičů,
 * - `centered`: dítě přesně pod středem rodičů, partneři se s počtem předků vzdalují,
 * - `compact`: totéž, ale kratší větev se zasune pod širší sousední.
 * U prvních dvou má otcova i matčina větev svůj pruh a cizí větve nikdy nejsou nad sebou.
 */
export type Ancestry = "couples" | "centered" | "compact";

export interface LayoutOptions extends Geometry {
  ancestors: boolean;
  descendants: boolean;
  /** Sourozenci výchozí osoby s potomky (strom příbuzenstva). */
  siblings?: boolean;
  line?: TreeLine;
  /**
   * Partner pod osobou (jako „rozrod“ v Ancestry 1): partneři potomka jsou pod ním,
   * mezi nimi spojnice s údaji o svatbě a děti každého svazku pod svým partnerem.
   * `unionGap` je pak mezera mezi osobou a partnerem do hloubky.
   */
  partnerBelow?: boolean;
  collapsedUp: Set<number>;
  collapsedDown: Set<number>;
  /**
   * Místo i pro neznámé předky: chybějící rodiče až do tolika generací nad osobou
   * dostanou prázdný rámeček, takže vývod je pravidelný a jde do něj vpisovat.
   * Jen u všech předků (ne u jedné linie).
   */
  blanks?: number;
  /** Uspořádání předků (výchozí partneři vedle sebe). */
  ancestry?: Ancestry;
}

type P = [number, number];

/** Převod logických souřadnic (u v generaci, v = hloubka) na plochu a kreslení spojnic. */
class Frame {
  readonly hor: boolean;
  readonly flip: boolean;
  readonly slanted: boolean;
  readonly boxW: number;
  readonly boxH: number;
  /** Rozměr boxu v generaci (šířka) a do hloubky. */
  readonly B: number;
  readonly D: number;
  /** Mezera mezi sourozenci, mezi generacemi a mezi partnery. */
  readonly GB: number;
  readonly GD: number;
  readonly GU: number;
  /** Šířky boxů jednotlivých osob (jen strom na výšku s proměnnou šířkou). */
  private readonly widths?: Map<number, number>;
  private readonly origin: P;

  constructor(g: Geometry) {
    this.origin = g.origin ?? [0, 0];
    this.hor = g.orientation === "horizontal";
    this.flip = !!g.flip;
    this.slanted = g.connectors === "slanted";
    const own = g.widths?.size ? g.widths : undefined;
    this.boxW = own && this.hor ? Math.max(...own.values()) : (g.boxW ?? BOX_W);
    if (own && !this.hor) this.widths = own;
    this.boxH = g.boxH ?? BOX_H;
    this.B = this.hor ? this.boxH : this.boxW;
    this.D = this.hor ? this.boxW : this.boxH;
    this.GB = this.hor ? GAP_H_BREADTH : GAP_X;
    this.GD = (this.hor ? GAP_H_DEPTH : GAP_Y) + (g.moreDepth ?? 0);
    this.GU = Math.max(this.GB, g.unionGap ?? this.GB);
  }

  /** Rozměr boxu osoby v generaci (u stromu na výšku jeho šířka). */
  b(id: number | null): number {
    if (id === null || !this.widths) return this.B;
    return this.widths.get(id < 0 ? UNKNOWN_FATHER : id) ?? this.B;
  }

  /** Vlastní šířka boxu osoby, liší-li se od výchozí. */
  w(id: number): number | undefined {
    const w = this.widths?.get(id < 0 ? UNKNOWN_FATHER : id);
    return w !== undefined && w !== this.boxW ? w : undefined;
  }

  /** Rámeček „partner neznámý“ u svazku osoby pohlaví `sex`. */
  unknownPartner(key: string, sex: string | undefined, u: number, v: number, gen: number, w = this.b(UNKNOWN_PARTNER)): BlankBox {
    const [x, y] = this.box(u, v);
    return { key, x, y, w: this.hor ? this.boxW : w, sex: sex === "Female" ? "Male" : "Female", gen, partner: true };
  }

  /** Bod plochy. */
  pt(u: number, v: number): P {
    u += this.origin[0];
    v += this.origin[1];
    if (!this.hor) return [u, this.flip ? -v : v];
    return [this.flip ? -v : v, u];
  }

  /** Levý horní roh boxu, jehož logický roh je (u, v). */
  box(u: number, v: number): P {
    u += this.origin[0];
    v += this.origin[1];
    if (!this.hor) return [u, this.flip ? -(v + this.D) : v];
    return [this.flip ? -(v + this.D) : v, u];
  }

  /** Směr na ploše k rodičům (proti směru hloubky). */
  toward(): P {
    const k = this.flip ? 1 : -1;
    return this.hor ? [k, 0] : [0, k];
  }

  path(points: P[]): string {
    return points
      .map(([u, v], i) => {
        const [x, y] = this.pt(u, v);
        return `${i ? "L" : "M"}${round(x)},${round(y)}`;
      })
      .join(" ");
  }

  /**
   * Spojnice od rodičů k dětem. `from` je střed spojnice partnerů (nebo spodek
   * jediného rodiče), `bottom` spodní hrana rodičů, `kids` středy horních hran dětí,
   * `at` hloubka vodorovné čáry (jinak uprostřed mezery).
   */
  fork(from: P, bottom: number, kids: P[], at?: number): string {
    const fu = snapStart(from[0], kids.map((k) => k[0]));
    const fv = from[1];
    const parts: string[] = [];
    const drop = fv < bottom ? this.path([from, [fu, bottom]]) : "";
    if (drop) parts.push(drop);
    if (this.slanted) {
      for (const k of kids) parts.push(this.path([[fu, bottom], k]));
      return parts.join(" ");
    }
    const top = Math.min(...kids.map((k) => k[1]));
    const bar = at ?? Math.max(bottom, top - this.GD / 2);
    const us = kids.map((k) => k[0]);
    parts.push(this.path([[fu, bottom], [fu, bar]]));
    const lo = Math.min(fu, ...us);
    const hi = Math.max(fu, ...us);
    if (hi > lo) parts.push(this.path([[lo, bar], [hi, bar]]));
    for (const k of kids) parts.push(this.path([[k[0], bar], k]));
    return parts.join(" ");
  }

  /**
   * Šikmé spojnice k jedinému dítěti vedou od každého rodiče zvlášť: dítě stojí pod středem
   * spojnice rodičů, takže čára z ní by byla svislá. `parents` jsou středy spodních hran.
   */
  vee(parents: P[], kids: P[]): string | null {
    if (!this.slanted || parents.length !== 2 || kids.length !== 1) return null;
    return parents.map((p) => this.path([p, kids[0]])).join(" ");
  }
}

/** Střed řádku o svatbě pod spodní hranou boxů a výška, kterou pod nimi s okrajem zabere. */
const ROW_MID = 17;
const ROW_ROOM = 27;

/**
 * Strom na výšku s řádky o svatbě: spojnice ke 3. a dalšímu partnerovi vedou až pod řádky,
 * mezera mezi generacemi proto musí být větší.
 */
function withRowRoom<G extends Geometry>(geo: G, unions: Map<number, TreeFamily[]>): G {
  if (!geo.rowW || geo.moreDepth !== undefined || geo.orientation === "horizontal") return geo;
  return { ...geo, moreDepth: [...unions.values()].some((us) => us.length > 2) ? 2 * ROW_ROOM : 0 };
}

/** Svazek pro řádek o svatbě; u neznámého otce není svatbu proč hledat. */
const coupleOf = (f: TreeFamily | null) => ((f?.partner1 ?? 0) < 0 || (f?.partner2 ?? 0) < 0 ? {} : { couple: f ? f.id : null });

/** Vynechá spojnice partnerů, které nejsou potřeba (u šikmých spojnic), pokud nenesou popisek svatby. */
export function withoutSpareLines(layout: Layout): Layout {
  return { ...layout, edges: layout.edges.filter((e) => !e.spare || e.label?.length) };
}

function round(n: number): number {
  return Math.round(n * 10) / 10;
}

function bounds(nodes: { x: number; y: number; w?: number }[], f: { boxW: number; boxH: number }) {
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  for (const n of nodes) {
    minX = Math.min(minX, n.x);
    minY = Math.min(minY, n.y);
    maxX = Math.max(maxX, n.x + (n.w ?? f.boxW));
    maxY = Math.max(maxY, n.y + f.boxH);
  }
  if (minX === Infinity) return { minX: 0, minY: 0, width: f.boxW, height: f.boxH };
  return { minX, minY, width: maxX - minX, height: maxY - minY };
}

/** Osoby, které jsou v části stromu víckrát (ztráta předků), dostanou číslo skupiny. */
function markDuplicates(nodes: NodeBox[]) {
  const count = new Map<number, number>();
  for (const n of nodes) count.set(n.person.id, (count.get(n.person.id) ?? 0) + 1);
  const group = new Map<number, number>();
  for (const n of nodes) {
    if (count.get(n.person.id)! < 2) continue;
    if (group.has(n.person.id)) n.repeat = true;
    else group.set(n.person.id, group.size + 1);
    n.dup = group.get(n.person.id);
  }
}

/** Klíče spojnic musí být jedinečné (seznam ve stromu se podle nich kreslí). */
function uniqueKeys(edges: Edge[]) {
  const seen = new Set<string>();
  for (const e of edges) {
    let k = e.key;
    for (let i = 2; seen.has(k); i++) k = `${e.key}~${i}`;
    e.key = k;
    seen.add(k);
  }
}

/** Zástupná osoba za neznámého otce. */
type StandIn = PersonRef & { link: number };

/**
 * Místo neznámých otců (`father_unknown`) dá do rodin zástupné osoby se záporným číslem, aby se
 * rozmístily jako každý jiný otec; `finish` z nich pak udělá rámečky „otec neznámý“. Kdo nemá
 * zapsanou ani matku, dostane kvůli tomu i zástupnou rodinu.
 */
function withUnknownFathers(g: TreeGraph): TreeGraph {
  const flagged = new Set(g.father_unknown ?? []);
  if (!flagged.size) return g;
  const sex = new Map(g.people.map((p) => [p.id, p.sex]));
  const people = [...g.people];
  const stand = (id: number, link: number) => {
    const person: StandIn = { id, name: "", sex: "Male", birth: null, death: null, living: false, portrait: null, link };
    people.push(person);
    return id;
  };
  const placed = new Set<number>();
  const families = g.families.map((f) => {
    const kids = f.children.filter((c) => flagged.has(c));
    if (!kids.length) return f;
    for (const c of kids) placed.add(c);
    const known = f.partner1 ?? f.partner2;
    if ((f.partner1 !== null && f.partner2 !== null) || (known !== null && sex.get(known) === "Male")) return f;
    const id = stand(-2 * f.id, known ?? kids[0]);
    return f.partner1 === null ? { ...f, partner1: id } : { ...f, partner2: id };
  });
  for (const c of flagged) {
    if (placed.has(c) || !sex.has(c)) continue;
    families.push({ id: -c, kind: "partners", partner1: stand(-2 * c - 1, c), partner2: null, position1: 0, position2: 0, children: [c] });
  }
  return { ...g, people, families, father_unknown: [] };
}

function finish(placed: NodeBox[], edges: Edge[], f: Frame, blanks: BlankBox[] = []): Layout {
  uniqueKeys(edges);
  const nodes = placed.filter((n) => n.person.id > 0);
  if (nodes.length < placed.length) {
    blanks = [...blanks];
    for (const n of placed) {
      if (n.person.id < 0) blanks.push({ key: `x${n.key}`, x: n.x, y: n.y, w: n.w ?? f.boxW, sex: "Male", gen: n.gen ?? 0, unknown: true, link: (n.person as StandIn).link, father: n.person.id });
    }
  }
  for (const e of edges) if (e.family !== undefined && e.family < 0) delete e.family;
  const all = blanks.length ? [...nodes, ...blanks] : nodes;
  return {
    nodes,
    edges,
    ...(blanks.length ? { blanks } : {}),
    ...bounds(all, f),
    boxW: f.boxW,
    boxH: f.boxH,
    orientation: f.hor ? "horizontal" : "vertical",
    flipped: f.flip,
  };
}

function indexGraph(g: TreeGraph) {
  const people = new Map(g.people.map((p) => [p.id, p]));
  const parentFamily = new Map<number, TreeFamily>();
  const unions = new Map<number, TreeFamily[]>();
  for (const f of g.families) {
    for (const c of f.children) if (!parentFamily.has(c)) parentFamily.set(c, f);
    for (const p of [f.partner1, f.partner2]) {
      if (p === null) continue;
      if (!unions.has(p)) unions.set(p, []);
      unions.get(p)!.push(f);
    }
  }
  for (const [p, us] of unions) unions.set(p, inUnionOrder(us, p));
  return { people, parentFamily, unions };
}

/** Otec a matka z rodiny (otec první); chybějící rodič je null. */
function fatherMother(f: TreeFamily, people: Map<number, PersonRef>): [number | null, number | null] {
  const ps = [f.partner1, f.partner2].map((p) => (p !== null && people.has(p) ? p : null)) as [number | null, number | null];
  const sex = (p: number | null) => (p === null ? null : people.get(p)!.sex);
  if (sex(ps[0]) === "Female" && sex(ps[1]) !== "Female") ps.reverse();
  return ps;
}

export function layoutTree(g: TreeGraph, opt: LayoutOptions): Layout {
  g = withUnknownFathers(g);
  const { people, parentFamily, unions } = indexGraph(g);
  const F = new Frame(opt.descendants && !opt.partnerBelow ? withRowRoom(opt, unions) : opt);
  const { D, GB, GD, GU } = F;
  const moreUp = new Set(g.more_ancestors);
  const moreDown = new Set(g.more_descendants);

  const nodes: NodeBox[] = [];
  const edges: Edge[] = [];
  /** Logická poloha boxu v generaci (levý okraj). */
  const uOf = new Map<NodeBox, number>();
  let counter = 0;

  function addNode(id: number, u: number, v: number, flags: Partial<NodeBox> = {}): NodeBox {
    const [x, y] = F.box(u, v);
    const node: NodeBox = {
      key: `${id}-${counter++}`,
      person: people.get(id)!,
      x,
      y,
      w: F.w(id),
      root: false,
      hasParents: parentFamily.has(id) || moreUp.has(id),
      hasChildren: (unions.get(id)?.length ?? 0) > 0 || moreDown.has(id),
      parentsShown: false,
      childrenShown: false,
      ...flags,
    };
    nodes.push(node);
    uOf.set(node, u);
    return node;
  }

  // ---- potomci ----
  const downSeen = new Set<number>();

  function unionsOf(id: number): TreeFamily[] {
    if (!opt.descendants || opt.collapsedDown.has(id)) return [];
    return unions.get(id) ?? [];
  }

  function partnerOf(f: TreeFamily, id: number): number | null {
    return f.partner1 === id ? f.partner2 : f.partner1;
  }

  /**
   * Mezera mezi osobou a partnery v řádku. U více svazků je na spojnici i číslo svazku
   * a kolem něj musí být vidět druh čáry; na šířku je popisek svatby pod ním, takže mezera
   * musí pojmout kroužek i popisek
   * (jinak by datum leželo pod boxem partnera).
   */
  const unionGapOf = (us: TreeFamily[]) => {
    if (us.length < 2) return GU;
    const labels = GU > GB;
    return Math.max(GU, F.hor && labels ? GU + 4 * BADGE_R + 4 : 2 * BADGE_R + 24);
  };
  /** Rozměr boxu partnera v generaci; bez zapsaného partnera rámečku „partner neznámý“. */
  const partnerB = (p: number | null) => F.b(p === null ? UNKNOWN_PARTNER : people.has(p) ? p : null);
  /** Šířka řádku osoby s partnery jejích svazků. */
  const rowWidth = (id: number, us: TreeFamily[]) => {
    const gap = unionGapOf(us);
    return us.reduce((w, f) => {
      return w + gap + partnerB(partnerOf(f, id));
    }, F.b(id));
  };

  const addUnknownPartner = (f: TreeFamily, id: number, u: number, v: number, gen: number) => {
    blanks.push(F.unknownPartner(`q${f.id}-${id}`, people.get(id)!.sex, u, v, gen));
  };

  const widthCache = new Map<number, number>();
  /** Střed boxu osoby v jejím pásu a posuny řádku a dětí svazků, aby čáry k dětem vedly rovně. */
  const centerCache = new Map<number, number>();
  const shiftCache = new Map<number, { row: number; groups: number[] }>();
  const below = !!opt.partnerBelow;
  /** Mezera mezi osobou a partnerem pod ní (místo na údaje o svatbě). */
  const anyMulti = [...unions.values()].some((us) => us.length > 1);
  const PG = Math.max(GD / 2, GU) + (below && anyMulti ? 2 * BADGE_R + 6 : 0);
  /** Šířka dětí jednoho svazku vedle sebe. */
  function kidsWidth(f: TreeFamily, stack: Set<number>): number {
    let w = 0;
    let count = 0;
    for (const c of f.children) {
      if (!people.has(c)) continue;
      w += downWidth(c, stack);
      count++;
    }
    return count ? w + GB * (count - 1) : 0;
  }
  /** Partner pod osobou: šířka sloupce svazku (partner nad svými dětmi). */
  const blockWidth = (id: number, f: TreeFamily, stack: Set<number>) => {
    const p = partnerOf(f, id);
    return Math.max(p === null || people.has(p) ? partnerB(p) : 0, kidsWidth(f, stack), opt.rowW ? F.B : 1);
  };
  function downWidth(id: number, stack: Set<number>): number {
    if (widthCache.has(id)) return widthCache.get(id)!;
    if (stack.has(id)) return F.b(id);
    stack.add(id);
    const us = unionsOf(id);
    if (below) {
      const blocks = us.reduce((w, f, i) => w + blockWidth(id, f, stack) + (i ? GB : 0), 0);
      stack.delete(id);
      const w = Math.max(F.b(id), blocks);
      widthCache.set(id, w);
      return w;
    }
    const row = rowWidth(id, us);
    const groups: KidRow[] = [];
    let kids = 0;
    for (const f of us) {
      const own = f.children.filter((c) => people.has(c));
      const start = kids;
      const centers: number[] = [];
      for (const c of own) {
        const cw = downWidth(c, stack);
        centers.push(kids + (centerCache.get(c) ?? cw / 2));
        kids += cw + GB;
      }
      groups.push({ from: 0, start, end: kids - GB, kids: centers, alone: own.length === 1 && !unionsOf(own[0]).length });
    }
    if (kids) kids -= GB;
    stack.delete(id);
    let w = Math.max(row, kids);
    // polohy vůči středu pásu: odkud vedou čáry k dětem svazků a kde děti stojí
    const gap = unionGapOf(us);
    const first = us.length < 2 ? 0 : partnerB(partnerOf(us[0], id)) + gap;
    let at = -row / 2 + first + F.b(id) + gap / 2;
    groups.forEach((k, i) => {
      if (us.length > 1 && i === 0) k.from = -row / 2 + first - gap / 2;
      else {
        k.from = at;
        at += partnerB(partnerOf(us[i], id)) + gap;
      }
      k.start -= kids / 2;
      k.end -= kids / 2;
      k.kids = k.kids.map((c) => c - kids / 2);
    });
    const shift = { row: 0, groups: [] as number[] };
    if (us.length === 1) {
      // děti se posunou pod spojnici rodičů; kde nemají místo, posune se řádek rodičů nad ně
      const want = wantedShift(groups[0]);
      const free = (w - kids) / 2;
      const k = Math.max(-free, Math.min(free, want));
      shift.groups = [k];
      shift.row = k - want;
      w = Math.max(w, row + 2 * Math.abs(shift.row));
    } else {
      // děti krajních svazků smí kousek vyčnívat z řádku, pás se o to rozšíří
      const room = w / 2 + NEAR;
      shift.groups = groupShifts(groups, -room, room, GB);
      groups.forEach((k, i) => {
        if (k.kids.length) w = Math.max(w, 2 * Math.abs(k.start + shift.groups[i]), 2 * Math.abs(k.end + shift.groups[i]));
      });
    }
    shiftCache.set(id, shift);
    centerCache.set(id, w / 2 - row / 2 + shift.row + first + F.b(id) / 2);
    widthCache.set(id, w);
    return w;
  }

  /** Umístí osobu s potomky do pásu začínajícího na u0. Vrací box osoby. */
  function placeDown(id: number, u0: number, v: number, isRoot: boolean, gen: number): NodeBox {
    downSeen.add(id);
    const width = downWidth(id, new Set());
    const us = unionsOf(id);
    if (below) return placeBelow(id, u0, v, isRoot, width, us, gen);
    const shift = shiftCache.get(id);
    const rowU = u0 + (width - rowWidth(id, us)) / 2 + (shift?.row ?? 0);
    const pb = partnerB;
    const GUM = unionGapOf(us);
    // u více svazků je 1. partner vlevo od osoby
    const pc = us.length < 2 ? rowU : rowU + pb(partnerOf(us[0], id)) + GUM;
    const node = addNode(id, pc, v, { root: isRoot, childrenShown: us.length > 0, gen });

    // děti všech svazků v jedné generaci pod osobou
    const groups = us.map((f) => f.children.filter((c) => people.has(c)));
    let kidsWidth = 0;
    let count = 0;
    for (const grp of groups) {
      for (const c of grp) {
        kidsWidth += downWidth(c, new Set());
        count++;
      }
    }
    if (count) kidsWidth += GB * (count - 1);
    let cu = u0 + (width - kidsWidth) / 2;

    const childV = v + D + GD;
    const unionV = v + D / 2;

    /** Děti svazku pod osobou; vrací středy jejich boxů. */
    const placeKids = (i: number): number[] => {
      const kidCenters: number[] = [];
      const by = shift?.groups[i] ?? 0;
      for (const c of groups[i]) {
        const w = downWidth(c, new Set());
        if (downSeen.has(c)) {
          // dítě už je ve stromu (např. svazek mezi příbuznými)
          cu += w + GB;
          continue;
        }
        const child = placeDown(c, cu + by, childV, false, gen + 1);
        kidCenters.push(uOf.get(child)! + F.b(c) / 2);
        cu += w + GB;
      }
      return kidCenters;
    };
    /** Spojnice k dětem od bodu `[mu, mv]` (u více svazků v barvě svazku a ve své výšce). */
    const joinKids = (f: TreeFamily, kids: number[], mu: number, mv: number, tone?: string, bar?: number) => {
      if (!kids.length) return;
      edges.push({
        key: `c${f.id}-${id}`,
        d: F.fork([mu, mv], v + D, kids.map((k) => [k, childV]), bar),
        ...(tone ? { tone } : {}),
      });
    };

    if (us.length < 2) {
      // jeden svazek: partner vpravo, spojnice mezi nimi, děti pod jejím středem
      const pu = rowU + F.b(id) + GU;
      us.forEach((f, i) => {
        const partner = partnerOf(f, id);
        if (partner !== null && people.has(partner)) {
          addNode(partner, pu, v, { childrenShown: false, hasChildren: false, partner: true, gen });
        } else if (partner === null) addUnknownPartner(f, id, pu, v, gen);
        const mu = pu - GU / 2;
        edges.push({
          key: `u${f.id}-${id}`,
          d: F.path([[rowU + F.b(id), unionV], [pu, unionV]]),
          union: true,
          ...unionDash(f.kind),
          family: f.id,
          ...coupleOf(f),
          mid: F.pt(mu, unionV),
        });
        joinKids(f, placeKids(i), mu, unionV);
      });
      return node;
    }

    // Více svazků: 1. partner vlevo, 2. vpravo a další za ním, takže svazky i děti jdou
    // zleva doprava, jak šly po sobě.
    // Svazky se sousedním partnerem mají spojnici mezi boxy, vzdálenější partneři
    // spojnici pod boxy přímo od osoby. Každý svazek má číslo a vlastní barvu.
    const order = [0, -1, ...us.map((_, i) => i).slice(1)];
    const at = new Map<number, number>();
    let u = rowU;
    for (const i of order) {
      if (i === -1) {
        u += F.b(id) + GUM;
        continue;
      }
      at.set(i, u);
      const partner = partnerOf(us[i], id);
      if (partner !== null && people.has(partner)) {
        addNode(partner, u, v, { childrenShown: false, hasChildren: false, partner: true, gen });
      } else if (partner === null) addUnknownPartner(us[i], id, u, v, gen);
      u += pb(partner) + GUM;
    }
    // děti svazků zleva doprava podle polohy partnerů, aby se čáry nekřížily
    const kidLines: { f: TreeFamily; kids: number[]; mu: number; mv: number; tone: string }[] = [];
    /** Odkud níž je pod boxy volno pro čáry k dětem (pod řádky o svatbě a spojnicemi ke vzdálenějším partnerům). */
    let free = v + D + (opt.rowW && !F.hor ? ROW_ROOM + 3 : BADGE_R + 4);
    for (const i of order) {
      if (i === -1) continue;
      const f = us[i];
      const n = i + 1;
      const tone = unionColor(n);
      const partner = partnerOf(f, id);
      const qu = at.get(i)!;
      let mu: number;
      let mv: number;
      let d: string;
      if (i < 2) {
        // sousední partner: spojnice mezi boxy
        const [a, b] = i === 0 ? [qu + pb(partner), pc] : [pc + F.b(id), qu];
        mu = (a + b) / 2;
        mv = unionV;
        d = F.path([[a, unionV], [b, unionV]]);
      } else {
        // vzdálenější partner: spojnice pod boxy od osoby k partnerovi
        const { drop, start } = farUnionLine(n, F.b(id), opt.rowW && !F.hor ? GAP_Y : GD);
        mv = v + D + drop + (opt.rowW && !F.hor ? ROW_ROOM : 0);
        const from = pc + F.b(id) / 2 + start;
        const to = qu + pb(partner) / 2;
        // číslo svazku v mezeře před partnerem
        mu = qu - GUM / 2;
        free = Math.max(free, mv + BADGE_R + 4);
        d = F.path([[from, v + D], [from, mv], [to, mv], [to, v + D]]);
      }
      // řádek o svatbě: na výšku pod boxem partnera, na šířku v mezeře vedle něj pod číslem svazku
      const row = F.hor ? { at: F.pt(i < 2 ? mu + BADGE_R + 12 : mu, unionV), max: i < 2 ? undefined : D } : { at: F.pt(qu + pb(partner) / 2, v + D + ROW_MID), max: pb(partner) };
      edges.push({ key: `u${f.id}-${id}`, d, union: true, ...unionDash(f.kind), family: f.id, ...coupleOf(f), row, mid: F.pt(mu, mv), badge: n, tone, ...(i < 2 ? {} : { inward: F.toward() }) });
      kidLines.push({ f, kids: placeKids(i), mu, mv, tone });
    }
    const bars = childBars(kidLines.map((k) => ({ from: k.mu, kids: k.kids })), childV - GD / 2, free, childV - 12);
    kidLines.forEach((k, i) => joinKids(k.f, k.kids, k.mu, k.mv, k.tone, bars[i]));
    return node;
  }

  /**
   * Partner pod osobou (rozrod): svazky jako sloupce pod osobou, v každém partner
   * a pod ním jeho děti s touto osobou. Osoba je nad středem všech sloupců.
   */
  function placeBelow(id: number, u0: number, v: number, isRoot: boolean, width: number, us: TreeFamily[], gen: number): NodeBox {
    const blocks = us.map((f) => blockWidth(id, f, new Set()));
    const all = blocks.reduce((w, b, i) => w + b + (i ? GB : 0), 0);
    const pv = v + D + PG;
    const childV = pv + D + GD;
    const many = us.length > 1;
    // nejdřív děti každého svazku, partner pak nad jejich středem (jako v Ancestry 1)
    let bu = u0 + (width - all) / 2;
    const cols = us.map((f, i) => {
      const bw = blocks[i];
      const partner = partnerOf(f, id);
      const has = partner === null || people.has(partner);
      let cu = bu + (bw - kidsWidth(f, new Set())) / 2;
      const kidCenters: number[] = [];
      for (const c of f.children) {
        if (!people.has(c)) continue;
        const w = downWidth(c, new Set());
        if (!downSeen.has(c)) {
          const child = placeDown(c, cu, childV, false, gen + 1);
          kidCenters.push(uOf.get(child)! + F.b(c) / 2);
        }
        cu += w + GB;
      }
      const qb = has ? partnerB(partner) : 0;
      const mid = kidCenters.length ? (kidCenters[0] + kidCenters[kidCenters.length - 1]) / 2 : bu + bw / 2;
      // partner nad středem dětí, ale ve svém sloupci
      const to = Math.min(bu + bw - qb / 2, Math.max(bu + qb / 2, mid));
      bu += bw + GB;
      return { f, partner, has, to, kidCenters };
    });
    // osoba nad středem svých partnerů (bez svazků uprostřed svého pásu)
    const from = cols.length ? (cols[0].to + cols[cols.length - 1].to) / 2 : u0 + width / 2;
    const pc = Math.min(u0 + width - F.b(id), Math.max(u0, from - F.b(id) / 2));
    const node = addNode(id, pc, v, { root: isRoot, childrenShown: us.length > 0, gen });
    const top = pc + F.b(id) / 2;
    // u více svazků se čáry k partnerům rozbíhají kousek pod osobou
    const splitV = v + D + Math.min(10, PG / 3);
    cols.forEach(({ f, partner, has, to, kidCenters }, i) => {
      if (has && partner === null) addUnknownPartner(f, id, to - partnerB(null) / 2, pv, gen);
      else if (has && partner !== null) addNode(partner, to - F.b(partner) / 2, pv, { childrenShown: false, hasChildren: false, partner: true, gen });
      const n = i + 1;
      const tone = many ? unionColor(n) : undefined;
      // spojnice osoba → partner (bez partnera k bodu, ze kterého vedou čáry k dětem)
      const end = has ? pv : pv + D / 2;
      const rowW = opt.rowW;
      const aligned = Math.abs(to - top) < 0.5;
      const straight = aligned || (F.slanted && !rowW);
      // s řádkem o svatbě se i šikmá čára srovná před ním, aby nevedla přes sousední řádky
      const turn = splitV + BADGE_R + 4;
      // víc partnerů na téže straně: vzdálenější odbočuje výš, aby čáry nesplynuly
      const side = Math.sign(to - top);
      const inner = straight ? 0 : cols.filter((c) => Math.sign(c.to - top) === side && Math.abs(c.to - top) < Math.abs(to - top) - 0.5).length;
      const split = splitV - Math.min(4 * inner, splitV - v - D - 2);
      const pts: P[] = straight ? [[top, v + D], [to, end]] : F.slanted ? [[top, v + D], [to, turn], [to, end]] : [[top, v + D], [top, split], [to, split], [to, end]];
      const mu = straight ? (top + to) / 2 : to;
      // číslo svazku nad popiskem svatby, obojí uprostřed svislé části čáry
      const mv = rowW && many ? turn : (straight ? (v + D + end) / 2 : (splitV + end) / 2) - (many ? BADGE_R + 1 : 0);
      // řádek o svatbě hned nad boxem partnera (na šířku před ním), číslo svazku je blíž k osobě
      const row = rowW ? { at: F.pt(to, v + D + PG - 5 - (F.hor ? rowW : 20) / 2), ...(F.hor ? {} : { max: has ? partnerB(partner) : F.B }) } : undefined;
      edges.push({
        key: `u${f.id}-${id}`,
        d: F.path(pts),
        union: true,
        ...unionDash(f.kind),
        family: f.id,
        ...coupleOf(f),
        ...(row ? { row } : {}),
        mid: F.pt(mu, mv),
        depthwise: true,
        ...(many ? { badge: n, tone } : {}),
      });
      if (kidCenters.length) {
        const from = has ? pv + D : end;
        edges.push({
          key: `c${f.id}-${id}`,
          d: F.fork([to, from], from, kidCenters.map((k) => [k, childV])),
          ...(tone ? { tone } : {}),
        });
      }
    });
    return node;
  }

  // ---- předci ----
  /** Zobrazení rodiče: dvojice [otec, matka] (jeden může chybět), nebo jen jeden v linii. */
  function parentsOf(id: number): { ps: (number | null)[]; family: TreeFamily } | null {
    if (!opt.ancestors || opt.collapsedUp.has(id)) return null;
    const f = parentFamily.get(id);
    if (!f) return null;
    if (line !== "all") {
      const ps = [f.partner1, f.partner2].map((p) => (p !== null && people.has(p) ? p : null));
      const sex = (p: number | null) => (p === null ? null : people.get(p)!.sex);
      const [want, other, fallback] = line === "agnatic" ? ["Male", "Female", ps[0]] : ["Female", "Male", ps[1]];
      const chosen = ps.find((p) => sex(p) === want) ?? (sex(fallback) !== other ? fallback : null);
      return chosen === null || chosen === undefined ? null : { ps: [chosen], family: f };
    }
    // otec vlevo (nahoře), matka vpravo (dole)
    const ps = fatherMother(f, people);
    if (ps[0] === null && ps[1] === null) return null;
    return { ps, family: f };
  }

  /**
   * Výskyt osoby v části předků s obrysem celé její větve. Měří se ve stejném pořadí,
   * v jakém se pak kreslí (otec, jeho předci, matka …), takže při ztrátě předků se větev
   * rozvine jen u prvního výskytu osoby a další výskyty jsou jen odkaz.
   */
  type Occ = {
    id: number | null;
    /** Rozsah větve po generacích (první je box osoby) vůči středu boxu osoby. */
    spans: P[];
    par: { ps: Occ[]; family: TreeFamily | null } | null;
    /** Středy boxů rodičů vůči středu boxu osoby. */
    at: number[];
  };
  const line = opt.line ?? "all";
  const ancestry = opt.ancestry ?? "couples";
  /** Kolik generací nad osobou dostanou neznámí předci prázdné místo (0 = žádné). */
  const blankGens = line === "all" && opt.ancestors ? (opt.blanks ?? 0) : 0;
  const blanks: BlankBox[] = [];
  /**
   * Složí větev osoby z větví rodičů: osoba je přesně pod středem spojnice rodičů (nebo pod
   * jediným rodičem) a rodiče stojí tak blízko, jak to dovolí pruhy jejich větví, u `compact`
   * jen boxy téže generace. U `couples` stojí otec (`side` −1) na konci svého pruhu a matka (1)
   * na začátku svého, takže jsou těsně vedle sebe a jejich rodiče se posunou nad pruh.
   */
  function branch(id: number | null, par: Occ["par"], side: number): Occ {
    const half = F.b(id) / 2;
    const own: P = [-half, half];
    if (!par) return { id, spans: [own], par, at: [] };
    const [a, b] = par.ps;
    if (!b) return { id, spans: [own, ...a.spans], par, at: [0] };
    let dist: number;
    if (ancestry === "compact") {
      const shared = Math.min(a.spans.length, b.spans.length);
      dist = Math.max(...a.spans.slice(0, shared).map((s, k) => s[1] - b.spans[k][0])) + GU;
    } else {
      dist = Math.max(...a.spans.map((s) => s[1])) - Math.min(...b.spans.map((s) => s[0])) + GU;
    }
    // střed mezery mezi boxy rodičů je nad středem osoby (boxy mohou být různě široké)
    let ua = -(dist + F.b(a.id) / 2 - F.b(b.id) / 2) / 2;
    if (ancestry === "couples" && side) {
      const lo = Math.min(...a.spans.map((s) => ua + s[0]), ...b.spans.map((s) => ua + dist + s[0]));
      const hi = Math.max(...a.spans.map((s) => ua + s[1]), ...b.spans.map((s) => ua + dist + s[1]));
      // kvůli kousku se rodiče neposouvají, čára k dítěti by těsně nad ním uskočila
      const by = side < 0 ? half - hi : -half - lo;
      if (side * by > NEAR) ua += by;
    }
    const ub = ua + dist;
    const spans: P[] = [own];
    for (let k = 0; k < Math.max(a.spans.length, b.spans.length); k++) {
      const [sa, sb] = [a.spans[k], b.spans[k]];
      spans.push([
        Math.min(sa ? ua + sa[0] : Infinity, sb ? ub + sb[0] : Infinity),
        Math.max(sa ? ua + sa[1] : -Infinity, sb ? ub + sb[1] : -Infinity),
      ]);
    }
    return { id, spans, par, at: [ua, ub] };
  }
  const blankOcc = (depth: number, side: number): Occ =>
    branch(null, depth < blankGens ? { ps: [blankOcc(depth + 1, -1), blankOcc(depth + 1, 1)], family: null } : null, side);
  const expanded = new Set<number>();
  function measure(id: number, stack: Set<number>, depth: number, side: number): Occ {
    const par = stack.has(id) ? null : parentsOf(id);
    // neznámí rodiče: prázdná místa (ne nad „otec neznámý“, u sbalené větve a u dalšího výskytu téže osoby)
    if (!par && id > 0 && depth < blankGens && !stack.has(id) && !opt.collapsedUp.has(id) && !expanded.has(id)) {
      return branch(id, blankOcc(depth, side).par, side);
    }
    if (!par || expanded.has(id)) return branch(id, null, side);
    expanded.add(id);
    stack.add(id);
    // chybějícímu rodiči se místo nedrží: jediný rodič je přímo nad dítětem (s prázdnými místy ano)
    const two = depth < blankGens || par.ps.filter((p) => p !== null).length === 2;
    const ps = par.ps.flatMap((p, i) => {
      // jediný rodič stojí nad dítětem, takže i na stejném konci pruhu
      const at = two ? (i === 0 ? -1 : 1) : side;
      return p !== null ? [measure(p, stack, depth + 1, at)] : depth < blankGens ? [blankOcc(depth + 1, at)] : [];
    });
    stack.delete(id);
    return branch(id, { ps, family: par.family }, side);
  }

  /**
   * Umístí předky osoby (výskyt `occ`), jejíž box je v generaci na u, v hloubce v. `kids`
   * jsou středy boxů, ke kterým vedou spojnice od rodičů (osoba a případně její sourozenci).
   * `node` je box osoby, u prázdného místa null (pak `gen` je jeho generace).
   */
  function placeUp(occ: Occ, u: number, v: number, node: NodeBox | null, kids?: number[], gen = 0) {
    const par = occ.par;
    if (!par) return;
    const { family, ps } = par;
    if (node) node.parentsShown = true;
    const key = node ? node.key : `b${blanks.length}-${u}`;
    const centersOfKids = kids ?? [u + F.b(occ.id) / 2];
    const anchor = (Math.min(...centersOfKids) + Math.max(...centersOfKids)) / 2;
    const pv = v - D - GD;
    const pgen = (node ? (node.gen ?? 0) : gen) - 1;
    const starts: number[] = [];
    ps.forEach((o, i) => {
      const bu = anchor + occ.at[i] - F.b(o.id) / 2;
      starts.push(bu);
      if (o.id === null) {
        const [x, y] = F.box(bu, pv);
        blanks.push({ key: `b${blanks.length}`, x, y, w: F.boxW, sex: i === 0 ? "Male" : "Female", gen: pgen });
        placeUp(o, bu, pv, null, undefined, pgen);
        return;
      }
      const n = addNode(o.id, bu, pv, { ancestor: true, gen: pgen, ...(occ.id !== null ? { child: occ.id } : {}) });
      placeUp(o, bu, pv, n);
    });
    const midV = pv + D / 2;
    const tops = centersOfKids.map((k): P => [k, v]);
    const vee = F.vee(starts.map((s, i): P => [s + F.b(ps[i].id) / 2, pv + D]), tops);
    let from: P;
    if (ps.length === 2) {
      // spojnice rodičů (svazek), z jejího středu spojnice k dětem
      const a = starts[0] + F.b(ps[0].id);
      const b = starts[1];
      const both = ps[0].id !== null && ps[1].id !== null;
      edges.push({
        key: `pu${key}`,
        d: F.path([[a, midV], [b, midV]]),
        union: true,
        ...(vee ? { spare: true } : {}),
        ...coupleOf(family),
        mid: F.pt((a + b) / 2, midV),
        ...(family && both ? { ...unionDash(family.kind), family: family.id } : {}),
      });
      from = [(a + b) / 2, midV];
    } else {
      from = [starts[0] + F.b(ps[0].id) / 2, pv + D];
    }
    edges.push({ key: `p${key}`, d: vee ?? F.fork(from, pv + D, tops) });
  }

  // sourozenci v generaci osoby (v pořadí z rodiny, tj. podle narození)
  const siblingIds = opt.siblings && opt.ancestors ? (parentFamily.get(g.root)?.children ?? []).filter((c) => people.has(c)) : [];
  let rootNode: NodeBox;
  if (siblingIds.length > 1) {
    let u = 0;
    const centers: number[] = [];
    let found: NodeBox | null = null;
    for (const c of siblingIds) {
      if (downSeen.has(c)) continue;
      const n = placeDown(c, u, 0, c === g.root, 0);
      if (c === g.root) found = n;
      centers.push(uOf.get(n)! + F.b(c) / 2);
      u += downWidth(c, new Set()) + GB;
    }
    rootNode = found ?? placeDown(g.root, u, 0, true, 0);
    placeUp(measure(g.root, new Set(), 0, 0), uOf.get(rootNode)!, 0, rootNode, centers);
  } else {
    rootNode = placeDown(g.root, 0, 0, true, 0);
    placeUp(measure(g.root, new Set(), 0, 0), uOf.get(rootNode)!, 0, rootNode);
  }
  markDuplicates(nodes.filter((n) => n.root || n.ancestor));

  return finish(nodes, edges, F, blanks);
}

/**
 * Strom „Rodina“: jeden svazek osoby. Nahoře rodiče obou partnerů, uprostřed
 * partneři, dole jejich děti. Bez svazku jen osoba s rodiči.
 */
export function layoutFamily(g: TreeGraph, family: number | null, geo: Geometry = {}): Layout {
  g = withUnknownFathers(g);
  const F = new Frame(geo);
  const { B, D, GB, GD, GU } = F;
  const { people, parentFamily } = indexGraph(g);
  const moreUp = new Set(g.more_ancestors);
  const nodes: NodeBox[] = [];
  const edges: Edge[] = [];
  const blanks: BlankBox[] = [];
  /** Pohlaví zapsaného partnera dvojice. */
  const sexOf = (pair: (number | null)[]) => pair.flatMap((p) => (p === null ? [] : [people.get(p)!.sex]))[0];
  let counter = 0;

  const add = (id: number, u: number, v: number, flags: Partial<NodeBox> = {}) => {
    const [x, y] = F.box(u, v);
    const n: NodeBox = {
      key: `${id}-${counter++}`,
      person: people.get(id)!,
      x,
      y,
      root: id === g.root,
      hasParents: parentFamily.has(id) || moreUp.has(id),
      hasChildren: false,
      parentsShown: false,
      childrenShown: false,
      ...flags,
    };
    nodes.push(n);
    return n;
  };

  const union = family === null ? undefined : g.families.find((f) => f.id === family);
  let partners: (number | null)[];
  if (union) {
    partners = fatherMother(union, people);
    // bez pohlaví nechá výchozí osobu vlevo
    if (partners[1] === g.root && people.get(g.root)?.sex !== "Female") partners.reverse();
  } else partners = [g.root];

  // šířka sloupce partnera podle jeho rodičů
  const parentsOf = (p: number | null): (number | null)[] => {
    if (p === null) return [];
    const f = parentFamily.get(p);
    if (!f || f === union) return [];
    const ps = fatherMother(f, people);
    return ps[0] === null && ps[1] === null ? [] : ps;
  };
  const cols = partners.map((p) => {
    const ps = parentsOf(p);
    const w = ps.length ? 2 * B + GU : B;
    return { p, ps, w };
  });

  const vParents = 0;
  const vPartners = D + GD;
  const vKids = 2 * (D + GD);
  // sloupce partnerů vedle sebe; partneři co nejblíž ke spojnici svazku
  const colGap = Math.max(GU, GB * 2);
  let u = 0;
  const partnerU: number[] = [];
  cols.forEach((c) => {
    // partner uprostřed pod svými rodiči
    const pu = u + (c.w - B) / 2;
    partnerU.push(pu);
    if (c.p !== null) add(c.p, pu, vPartners, { partner: c.p !== g.root, gen: 0 });
    else blanks.push(F.unknownPartner(`q${pu}`, sexOf(partners), pu, vPartners, 0, B));
    if (c.ps.length) {
      const starts = [u, u + B + GU];
      c.ps.forEach((pp, j) => pp !== null && add(pp, starts[j], vParents, { ancestor: true, gen: -1, child: c.p! }));
      const midV = vParents + D / 2;
      const top: P[] = [[pu + B / 2, vPartners]];
      const vee = F.vee(starts.filter((_, j) => c.ps[j] !== null).map((s): P => [s + B / 2, vParents + D]), top);
      let from: P;
      if (c.ps[0] !== null && c.ps[1] !== null) {
        const a = starts[0] + B;
        const b = starts[1];
        const pf = parentFamily.get(c.p!)!;
        edges.push({ key: `pu${c.p}`, d: F.path([[a, midV], [b, midV]]), union: true, ...(vee ? { spare: true } : {}), ...unionDash(pf.kind), family: pf.id, ...coupleOf(pf), mid: F.pt((a + b) / 2, midV) });
        from = [(a + b) / 2, midV];
      } else {
        const j = c.ps[0] !== null ? 0 : 1;
        from = [starts[j] + B / 2, vParents + D];
      }
      edges.push({ key: `p${c.p}`, d: vee ?? F.fork(from, vParents + D, top) });
    }
    u += c.w + colGap;
  });

  if (union) {
    const midV = vPartners + D / 2;
    let from: P;
    if (cols.length === 2) {
      const a = partnerU[0] + B;
      const b = partnerU[1];
      edges.push({ key: `u${union.id}`, d: F.path([[a, midV], [b, midV]]), union: true, ...unionDash(union.kind), family: union.id, ...coupleOf(union), mid: F.pt((a + b) / 2, midV) });
      from = [(a + b) / 2, midV];
    } else {
      from = [partnerU[0] + B / 2, vPartners + D];
    }
    const kids = union.children.filter((c) => people.has(c));
    if (kids.length) {
      const total = kids.length * B + (kids.length - 1) * GB;
      let ku = from[0] - total / 2;
      const centers: P[] = [];
      for (const k of kids) {
        add(k, ku, vKids, { gen: 1 });
        centers.push([ku + B / 2, vKids]);
        ku += B + GB;
      }
      edges.push({ key: `c${union.id}`, d: F.fork(from, vPartners + D, centers) });
    }
  }
  return finish(nodes, edges, F, blanks);
}

/**
 * Širší „Rodina“: navíc sourozenci a prarodiče obou partnerů, děti prarodičů s partnery
 * (strýcové a tety) a bratranci a sestřenice. Sourozenci partnerů stojí na vnější straně
 * dvojice, takže partneři k sobě mají blízko. Sourozenci otce jsou vlevo od něj a sourozenci matky vpravo
 * od ní, takže rodiče stojí vedle sebe a čáry se nekříží.
 */
export function layoutWideFamily(g: TreeGraph, family: number | null, geo: Geometry = {}): Layout {
  g = withUnknownFathers(g);
  const { people, parentFamily, unions } = indexGraph(g);
  geo = withRowRoom({ ...geo, widths: undefined }, unions);
  const F = new Frame(geo);
  const { B, D, GB, GD, GU } = F;
  const nodes: NodeBox[] = [];
  const blanks: BlankBox[] = [];
  const edges: Edge[] = [];
  const step = D + GD;
  /** Hloubka řádku generace (prarodiče −2, rodiče −1, partneři 0, děti 1). */
  const row = (gen: number) => (gen + 2) * step;
  let counter = 0;

  const add = (id: number, u: number, gen: number, flags: Partial<NodeBox> = {}) => {
    const [x, y] = F.box(u, row(gen));
    nodes.push({
      key: `${id}-${counter++}`,
      person: people.get(id)!,
      x,
      y,
      root: false,
      hasParents: parentFamily.has(id),
      hasChildren: false,
      parentsShown: false,
      childrenShown: false,
      gen,
      ...flags,
    });
  };

  const union = family === null ? undefined : g.families.find((f) => f.id === family);
  let partners: (number | null)[] = [g.root];
  if (union) {
    partners = fatherMother(union, people);
    // bez pohlaví nechá výchozí osobu vlevo
    if (partners[1] === g.root && people.get(g.root)?.sex !== "Female") partners.reverse();
  }

  /** Rodiče osoby (otec, matka) a rodina, ze které pochází. */
  const parentsOf = (id: number) => {
    const f = parentFamily.get(id);
    if (!f || f === union) return null;
    const ps = fatherMother(f, people);
    return ps[0] === null && ps[1] === null ? null : { f, ps };
  };

  /**
   * Dvojice rodičů (levé okraje boxů `at`) v generaci `gen` a spojnice k dětem
   * (středy jejich boxů).
   */
  const placeCouple = (f: TreeFamily, ps: (number | null)[], at: (number | null)[], gen: number, kids: number[], child: number) => {
    const v = row(gen);
    const midV = v + D / 2;
    ps.forEach((p, i) => p !== null && add(p, at[i]!, gen, { ancestor: true, child }));
    const tops = kids.map((k): P => [k, v + step]);
    const vee = F.vee(at.flatMap((a, i): P[] => (ps[i] !== null ? [[a! + B / 2, v + D]] : [])), tops);
    let from: P;
    if (ps[0] !== null && ps[1] !== null) {
      const a = at[0]! + B;
      const b = at[1]!;
      edges.push({ key: `pu${f.id}`, d: F.path([[a, midV], [b, midV]]), union: true, ...(vee ? { spare: true } : {}), ...unionDash(f.kind), family: f.id, ...coupleOf(f), mid: F.pt((a + b) / 2, midV) });
      from = [(a + b) / 2, midV];
    } else {
      from = [at[ps[0] !== null ? 0 : 1]! + B / 2, v + D];
    }
    edges.push({ key: `p${f.id}`, d: vee ?? F.fork(from, v + D, tops) });
  };

  /** Strýc nebo teta s partnery a dětmi: rozvržení potomků jen s jejich svazky. */
  const relativeGraph = (id: number): TreeGraph => ({ ...g, root: id, families: unions.get(id) ?? [], more_ancestors: [], more_descendants: [] });
  const relativeLayout = (id: number, origin: P) =>
    layoutTree(relativeGraph(id), {
      ...geo,
      origin,
      ancestors: false,
      descendants: true,
      collapsedUp: new Set(),
      // bratranci už bez vlastních svazků (i kdyby byly ve výřezu)
      collapsedDown: new Set((unions.get(id) ?? []).flatMap((f) => f.children).filter((c) => c !== id)),
    });
  /** Levý okraj a šířka rozvržení v generaci. */
  const span = (l: Layout): P => (F.hor ? [l.minY, l.height] : [l.minX, l.width]);

  /**
   * Větev rodiče: jeho sourozenci s rodinami na straně `side` (−1 vlevo, 1 vpravo) a jeho
   * rodiče nad středem všech. Polohy jsou vůči levému okraji boxu rodiče. `reserve` je místo
   * vedle rodiče, které pod ním zabírají jeho děti (partner a jeho sourozenci): strýcové
   * s dětmi stojí až za ním.
   */
  type Branch = {
    id: number;
    siblings: { id: number; u: number }[];
    couple: { f: TreeFamily; ps: (number | null)[]; at: (number | null)[]; kids: number[] } | null;
    /** Rozsah řádku prarodičů a celé větve. */
    top: P;
    all: P;
  };
  const branchOf = (id: number, side: number, reserve: number): Branch => {
    const par = parentsOf(id);
    if (!par) return { id, siblings: [], couple: null, top: [0, B], all: [0, B] };
    const ids = par.f.children.filter((c) => c !== id && people.has(c));
    if (side < 0) ids.reverse();
    const siblings: { id: number; u: number }[] = [];
    const kids = [B / 2];
    let lo = 0;
    let hi = B;
    for (const s of ids) {
      const l = relativeLayout(s, [0, 0]);
      const [start, width] = span(l);
      if (l.nodes.some((n) => (n.gen ?? 0) > 0)) {
        lo = Math.min(lo, -reserve);
        hi = Math.max(hi, B + reserve);
      }
      const u = side < 0 ? lo - GB - width - start : hi + GB - start;
      siblings.push({ id: s, u });
      const own = l.nodes.find((n) => n.root)!;
      kids.push(u + (F.hor ? own.y : own.x) + B / 2);
      if (side < 0) lo -= GB + width;
      else hi += GB + width;
    }
    const center = (Math.min(...kids) + Math.max(...kids)) / 2;
    const two = par.ps[0] !== null && par.ps[1] !== null;
    const half = two ? B + GU / 2 : B / 2;
    const at = two ? [center - half, center + GU / 2] : par.ps.map((p) => (p === null ? null : center - half));
    return {
      id,
      siblings,
      couple: { f: par.f, ps: par.ps, at, kids },
      top: [center - half, center + half],
      all: [Math.min(lo, center - half), Math.max(hi, center + half)],
    };
  };

  /** Sloupec partnera: větve jeho rodičů, poloha partnera a rozsah vůči boxu prvního rodiče. */
  const columnOf = (id: number | null, col: number) => {
    const par = id === null ? null : parentsOf(id);
    if (id === null || !par) return { id, par: null, branches: [], at: [] as number[], kids: [], lo: 0, hi: B };
    // osoba a její sourozenci podle narození, u dvojice osoba na straně partnera
    const others = par.f.children.filter((c) => c !== id && people.has(c));
    const kids = !union ? par.f.children.filter((c) => people.has(c)) : col === 0 ? [...others, id] : [id, ...others];
    const kidsW = kids.length * B + (kids.length - 1) * GB;
    const known = par.ps.filter((p) => p !== null).length;
    const reserve = Math.max(0, (kidsW - (known === 2 ? 2 * B + GU : B)) / 2);
    const branches = par.ps.flatMap((p, i) => (p === null ? [] : [branchOf(p, i === 0 ? -1 : 1, reserve)]));
    const at = [0];
    if (branches.length > 1) {
      // rodiče co nejblíž k sobě, prarodiče z obou stran se nesmí překrýt
      at.push(Math.max(B + GU, branches[0].top[1] - branches[1].top[0] + 2 * GB));
    }
    const start = (at[at.length - 1] + B - kidsW) / 2;
    return {
      id,
      par,
      branches,
      at,
      kids: kids.map((k, i) => ({ id: k, u: start + i * (B + GB) })),
      lo: Math.min(start, ...branches.map((b, i) => at[i] + b.all[0])),
      hi: Math.max(start + kidsW, ...branches.map((b, i) => at[i] + b.all[1])),
    };
  };

  const colGap = Math.max(GU, GB * 2);
  const partnerU: number[] = [];
  /** Boxy strýců, tet a bratranců (mohou stát mezi partnery). */
  const relatives: NodeBox[] = [];
  let left = 0;
  for (const c of partners.map(columnOf)) {
    const u = left - c.lo;
    const pu = u + (c.kids.find((k) => k.id === c.id)?.u ?? 0);
    partnerU.push(pu);
    for (const k of c.kids) if (k.id !== c.id) add(k.id, u + k.u, 0);
    if (c.id !== null) add(c.id, pu, 0, { root: c.id === g.root, partner: c.id !== g.root });
    else blanks.push(F.unknownPartner(`q${counter++}`, partners.flatMap((p) => (p === null ? [] : [people.get(p)!.sex]))[0], pu, row(0), 0, B));
    if (c.par) {
      const at = c.par.ps.map((p) => (p === null ? null : u + c.at[c.branches.findIndex((b) => b.id === p)]));
      placeCouple(c.par.f, c.par.ps, at, -1, c.kids.map((k) => u + k.u + B / 2), c.id!);
    }
    c.branches.forEach((b, i) => {
      const bu = u + c.at[i];
      if (b.couple) {
        placeCouple(b.couple.f, b.couple.ps, b.couple.at.map((x) => (x === null ? null : bu + x)), -2, b.couple.kids.map((k) => bu + k), b.id);
      }
      for (const s of b.siblings) {
        const l = relativeLayout(s.id, [bu + s.u, row(-1)]);
        for (const n of l.nodes) {
          const node = { ...n, key: `${n.person.id}-${counter++}`, root: false, hasParents: parentFamily.has(n.person.id), gen: (n.gen ?? 0) - 1 };
          nodes.push(node);
          relatives.push(node);
        }
        for (const b of l.blanks ?? []) blanks.push({ ...b, key: `${b.key}-${counter++}`, gen: b.gen - 1 });
        edges.push(...l.edges);
      }
    });
    left = u + c.hi + colGap;
  }

  if (union) {
    const v = row(0);
    const midV = v + D / 2;
    let from: P;
    let bottom = v + D;
    let kidsV = row(1);
    if (partners.length === 2) {
      const a = partnerU[0] + B;
      const b = partnerU[1];
      const mu = (a + b) / 2;
      const between = relatives.some((n) => {
        const nu = F.hor ? n.y : n.x;
        return n.gen === 0 && nu > partnerU[0] && nu < b;
      });
      if (between) {
        // mezi partnery stojí bratranci: spojnice vede pod boxy. Na šířku je popisek svatby
        // v mezeře mezi generacemi, takže musí být širší.
        const labels = GU > GB;
        const drop = F.hor && geo.rowW ? geo.rowW / 2 + 8 : F.hor && labels ? 62 : geo.rowW ? ROW_MID : GD / 4;
        if (F.hor && labels) kidsV += geo.rowW ?? 90;
        bottom = v + D + drop;
        const [p, q] = [partnerU[0] + B / 2, partnerU[1] + B / 2];
        edges.push({
          key: `u${union.id}`,
          d: F.path([[p, v + D], [p, bottom], [q, bottom], [q, v + D]]),
          union: true,
          ...unionDash(union.kind),
          family: union.id,
          ...coupleOf(union),
          row: { at: F.pt(mu, bottom) },
          mid: F.pt(mu, bottom),
        });
        from = [mu, bottom];
      } else {
        edges.push({ key: `u${union.id}`, d: F.path([[a, midV], [b, midV]]), union: true, ...unionDash(union.kind), family: union.id, ...coupleOf(union), mid: F.pt(mu, midV) });
        from = [mu, midV];
      }
    } else {
      from = [partnerU[0] + B / 2, v + D];
    }
    const kids = union.children.filter((c) => people.has(c));
    if (kids.length) {
      const shift = kidsV - row(1);
      let ku = from[0] - (kids.length * B + (kids.length - 1) * GB) / 2;
      const centers: P[] = [];
      for (const k of kids) {
        add(k, ku, 1);
        if (shift) {
          const n = nodes[nodes.length - 1];
          [n.x, n.y] = F.box(ku, kidsV);
        }
        centers.push([ku + B / 2, kidsV]);
        ku += B + GB;
      }
      edges.push({ key: `c${union.id}`, d: F.fork(from, bottom, centers) });
    }
  }
  // sňatky mezi příbuznými: tatáž osoba může být ve stromu víckrát
  markDuplicates(nodes);
  return finish(nodes, edges, F, blanks);
}

/** Místa kroužků +/− pro rozbalení předků a potomků u boxu. */
export function handles(n: NodeBox, layout: Layout): { up: P; down: P } {
  const w = n.w ?? layout.boxW ?? BOX_W;
  const h = layout.boxH ?? BOX_H;
  if (layout.orientation !== "horizontal") {
    const top: P = [n.x + w / 2, n.y];
    const bottom: P = [n.x + w / 2, n.y + h];
    return layout.flipped ? { up: bottom, down: top } : { up: top, down: bottom };
  }
  const left: P = [n.x, n.y + h / 2];
  const right: P = [n.x + w, n.y + h / 2];
  return layout.flipped ? { up: right, down: left } : { up: left, down: right };
}

// ---- texty v boxech (strom na obrazovce i při exportu) ----

/** Roky narození a úmrtí do boxu. */
export function years(p: PersonRef): string {
  const y = (s: string | null) => shownYear(s) || (s ?? "");
  const b = y(p.birth);
  const d = y(p.death);
  if (!b && !d) return "";
  return d ? `${b ? "* " + b : ""} † ${d}`.trim() : `* ${b}`;
}

function cut(s: string, max: number): string {
  return s.length > max ? s.slice(0, max - 1) + "…" : s;
}

export function splitName(name: string, portrait: boolean): [string, string] {
  const max = portrait ? 15 : 20;
  const parts = (name || "(bez jména)").split(" ");
  if (parts.length < 2) return [cut(parts[0], max), ""];
  return [cut(parts.slice(0, -1).join(" "), max + 2), cut(parts[parts.length - 1], max)];
}

/** Sloučí dva výřezy rodokmenu (rozbalení větve za hranicí počtu generací). */
export function mergeGraphs(a: TreeGraph, b: TreeGraph): TreeGraph {
  const people = new Map(a.people.map((p) => [p.id, p]));
  for (const p of b.people) if (!people.has(p.id)) people.set(p.id, p);
  const families = new Map(a.families.map((f) => [f.id, { ...f, children: [...f.children] }]));
  for (const f of b.families) {
    const have = families.get(f.id);
    if (!have) families.set(f.id, { ...f, children: [...f.children] });
    else if (have.children.every((c) => f.children.includes(c))) have.children = [...f.children];
    else for (const c of f.children) if (!have.children.includes(c)) have.children.push(c);
  }
  return {
    root: a.root,
    people: [...people.values()],
    families: [...families.values()],
    more_ancestors: [...new Set([...a.more_ancestors, ...b.more_ancestors])],
    more_descendants: [...new Set([...a.more_descendants, ...b.more_descendants])],
    father_unknown: [...new Set([...(a.father_unknown ?? []), ...(b.father_unknown ?? [])])],
    both_parents: [...new Set([...(a.both_parents ?? []), ...(b.both_parents ?? [])])],
  };
}
