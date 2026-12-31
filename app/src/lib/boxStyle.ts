// Vzhled boxů ve stromech a zobrazeních: šablona řádků s údaji osoby
// (jako „vzor řádků“ v Ancestry 1), šířka boxu, portrét barevně, černobíle
// nebo bez a popisek svatby u spojnice partnerů.
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n";
import { BOX_H, BOX_W, splitName, years, type Edge, type Layout } from "./treeLayout";
import type { PersonRef } from "./types";
import { nameMode } from "./nameDisplay.svelte";
import { diedYoung, isHomeAncestor } from "./features/marks/marks.svelte";
import { measuredFamily, treeFont, type TreeFont } from "./features/tree-font/fonts.svelte";

export interface BoxLine {
  text: string;
  bold?: boolean;
}

export type PhotoMode = "color" | "gray" | "none";
export type PortraitShape = "round" | "square";

export interface BoxStyle {
  lines: BoxLine[];
  wide: boolean;
  /** Proměnná šířka boxů: každý box je široký podle svého textu (výchozí). */
  auto?: boolean;
  photo: PhotoMode;
  /** Portrét nad řádky s údaji (užší a vyšší box), jinak vlevo vedle nich. */
  portraitTop?: boolean;
  /** Tvar portrétu pro obě umístění (chybí = podle umístění: nad jménem hranatý, vedle jména kulatý). */
  portraitShape?: PortraitShape;
  /** Šablona popisku svatby (nejvýš dva řádky); prázdná = bez popisku. */
  wedding: string[];
  /** Děti zemřelé mladší než tolik let menší a šedě (chybí = vypnuto). */
  youngDead?: number;
  /** Zvýraznit přímé předky domovské osoby (výchozí vypnuto; nezávisí na volbě pro kartu a seznam). */
  homeAncestors?: boolean;
  /** Boxy každé druhé generace s jemně odlišným pozadím (výchozí vypnuto). */
  altGen?: boolean;
  /**
   * Vlastní barvy střídaných generací: [generace výchozí osoby, další generace].
   * Chybí = výchozí barvy podle motivu (a ve tmavém motivu tmavé).
   */
  altColors?: [string, string];
  /** Písmo celého stromu (chybí = běžné). */
  font?: TreeFont;
}

/** Přednastavené barvy střídání generací (jak vypadají ve světlém výchozím motivu). */
export const ALT_DEFAULTS: [string, string] = ["#ffffff", "#f0f4fc"];
const HEX = /^#[0-9a-f]{6}$/i;
/** Vlastní barvy generací, jen pokud se aspoň jedna liší od přednastavené. */
function altColors(v: unknown): [string, string] | undefined {
  if (!Array.isArray(v) || v.length !== 2 || !v.every((c) => typeof c === "string" && HEX.test(c))) return undefined;
  const c = [v[0].toLowerCase(), v[1].toLowerCase()] as [string, string];
  return c[0] === ALT_DEFAULTS[0] && c[1] === ALT_DEFAULTS[1] ? undefined : c;
}

export const DEFAULT_BOX: BoxStyle = {
  lines: [{ text: "{jméno}" }, { text: "{příjmení}", bold: true }, { text: "{roky}" }],
  wide: false,
  auto: true,
  photo: "color",
  // popisek svatby u spojnice partnerů jako v Ancestry 1
  wedding: ["⚭ {svatba}"],
};

/** Vzhled starších uložených zobrazení, která vlastní vzhled nemají (pevná šířka, bez popisku svatby). */
export const LEGACY_VIEW_BOX: BoxStyle = { ...DEFAULT_BOX, auto: false, wedding: [] };

/** Údaje, které jdou vložit do šablony boxu osoby. */
export const PERSON_TOKENS: { token: string; key: string }[] = [
  { token: "jméno", key: "given" },
  { token: "příjmení", key: "surname" },
  { token: "rodné příjmení", key: "birth_surname" },
  { token: "příjmení po sňatku", key: "married_surname" },
  // jako <bnamemname> a <mnamebname> v Ancestry 1: druhé příjmení v závorce, jen když se liší
  { token: "rodné (po sňatku)", key: "birth_married" },
  { token: "po sňatku (rodné)", key: "married_birth" },
  { token: "přezdívka", key: "nickname" },
  { token: "titul před", key: "title_before" },
  { token: "titul za", key: "title_after" },
  { token: "roky", key: "years" },
  { token: "věk", key: "age" },
  { token: "narození", key: "birth" },
  { token: "místo narození", key: "birth_place" },
  { token: "křest", key: "baptism" },
  { token: "místo křtu", key: "baptism_place" },
  { token: "úmrtí", key: "death" },
  { token: "místo úmrtí", key: "death_place" },
  { token: "příčina úmrtí", key: "death_cause" },
  { token: "pohřeb", key: "burial" },
  { token: "místo pohřbu", key: "burial_place" },
  { token: "povolání", key: "occupation" },
  { token: "všechna povolání", key: "occupation_all" },
  { token: "vzdělání", key: "education" },
  { token: "bydliště", key: "residence" },
  { token: "ID", key: "ident" },
];

/**
 * Vlastní údaje osoby 1–5: v šabloně mají pevnou značku {vlastní 1}, v okně se ukazují
 * pod názvem z Rodokmen › Názvy vlastních údajů (přejmenování šablonu nerozbije).
 */
export const CUSTOM_TOKENS: { token: string; key: string }[] = [1, 2, 3, 4, 5].map((n) => ({ token: `vlastní ${n}`, key: `custom${n}` }));

export const UNION_TOKENS: { token: string; key: string }[] = [
  { token: "svatba", key: "wedding" },
  { token: "místo svatby", key: "wedding_place" },
  { token: "rozvod", key: "divorce" },
  { token: "místo rozvodu", key: "divorce_place" },
];

/** Hotové šablony k rychlému výběru. */
export const PRESETS: { label: string; style: Partial<BoxStyle> }[] = [
  { get label() { return t().boxStyle.presetNameYears; }, style: { lines: DEFAULT_BOX.lines } },
  {
    get label() { return t().boxStyle.presetNameDates; },
    // celá data na jednom řádku; u žijící osoby zůstane jen „* datum“
    style: { lines: [{ text: "{jméno} {příjmení}", bold: true }, { text: "* {narození} † {úmrtí}" }] },
  },
  {
    get label() { return t().boxStyle.presetDates; },
    style: {
      lines: [
        { text: "{titul před} {jméno} {titul za}" },
        { text: "{příjmení}", bold: true },
        { text: "* {narození} {místo narození}" },
        { text: "† {úmrtí} {místo úmrtí}" },
      ],
      wide: true,
    },
  },
  {
    get label() { return t().boxStyle.presetOccupation; },
    style: {
      lines: [{ text: "{jméno} {příjmení}", bold: true }, { text: "{roky}" }, { text: "{povolání}" }],
    },
  },
  { get label() { return t().boxStyle.presetName; }, style: { lines: [{ text: "{jméno}" }, { text: "{příjmení}", bold: true }] } },
];

/** Ukazuje vzhled popisek svatby u partnerů? */
export const weddingShown = (style: Pick<BoxStyle, "wedding">) => style.wedding.some((l) => l.trim());

/** Věková hranice dětí zemřelých v útlém věku (1–30 let), jinak undefined. */
function youngLimit(v: unknown): number | undefined {
  const n = Math.round(Number(v));
  return Number.isFinite(n) && n >= 1 ? Math.min(30, n) : undefined;
}

export function normalizeStyle(raw: unknown): BoxStyle {
  const s = (raw && typeof raw === "object" ? raw : {}) as Partial<BoxStyle>;
  const lines = Array.isArray(s.lines)
    ? s.lines.filter((l) => l && typeof l.text === "string").map((l) => ({ text: l.text, bold: !!l.bold })).slice(0, 8)
    : DEFAULT_BOX.lines;
  return {
    lines: lines.length ? lines : DEFAULT_BOX.lines,
    wide: !!s.wide,
    // proměnná šířka je výchozí
    auto: s.auto === undefined ? true : !!s.auto,
    photo: s.photo === "gray" || s.photo === "none" ? s.photo : "color",
    portraitTop: !!s.portraitTop,
    ...(s.portraitShape === "round" || s.portraitShape === "square" ? { portraitShape: s.portraitShape } : {}),
    // uložený vzhled má popisek svatby vždy (i prázdný), chybí jen u výchozího
    wedding: Array.isArray(s.wedding) ? s.wedding.filter((l) => typeof l === "string").slice(0, 2) : [...DEFAULT_BOX.wedding],
    ...(youngLimit(s.youngDead) ? { youngDead: youngLimit(s.youngDead) } : {}),
    ...(s.homeAncestors ? { homeAncestors: true } : {}),
    ...(s.altGen ? { altGen: true } : {}),
    ...(altColors(s.altColors) ? { altColors: altColors(s.altColors) } : {}),
    ...(treeFont(s.font) ? { font: treeFont(s.font) } : {}),
  };
}

/**
 * Vzhled boxů všech stromů a Mých stromů (pamatuje si ho počítač, platí pro každý rodokmen).
 * Uložené vzhledy z doby, kdy proměnná šířka a popisek svatby nebyly výchozí, je jednou zapnou.
 */
export function savedTreeStyle(): BoxStyle {
  try {
    const style = normalizeStyle(JSON.parse(localStorage.getItem("treeBox") ?? "{}"));
    const stored = !!localStorage.getItem("treeBox");
    if (!localStorage.getItem("treeBoxAuto")) {
      localStorage.setItem("treeBoxAuto", "1");
      style.auto = true;
      if (stored) saveTreeStyle(style);
    }
    if (!localStorage.getItem("treeBoxWedding")) {
      localStorage.setItem("treeBoxWedding", "1");
      if (!weddingShown(style)) style.wedding = [...DEFAULT_BOX.wedding];
      if (stored) saveTreeStyle(style);
    }
    return style;
  } catch {
    return normalizeStyle({});
  }
}

export function saveTreeStyle(style: BoxStyle) {
  localStorage.setItem("treeBox", JSON.stringify(style));
}

/** Výška místa pro portrét nad řádky (okraj, portrét a mezera pod ním). */
export const PORTRAIT_TOP_H = 72;

/** Je portrét nad řádky s údaji? */
export function portraitOnTop(style: Pick<BoxStyle, "photo" | "portraitTop">): boolean {
  return !!style.portraitTop && style.photo !== "none";
}

/** Jaký tvar portrét má: vybraný, jinak podle umístění. */
export function shapeOfPortrait(style: Pick<BoxStyle, "portraitTop" | "portraitShape">): PortraitShape {
  return style.portraitShape ?? (style.portraitTop ? "square" : "round");
}

/** Odsazení textu od levého okraje boxu: vedle portrétu, nebo jen za pruhem pohlaví. */
function textInset(portrait: boolean, top: boolean): number {
  return portrait && !top ? 58 : 14;
}

export function boxSize(style: BoxStyle): { boxW: number; boxH: number } {
  const text = Math.max(BOX_H, 18 + 16 * style.lines.length);
  // portrét nahoře: box je vyšší, ale nepotřebuje místo na portrét vedle textu
  if (portraitOnTop(style)) return { boxW: style.wide ? 200 : 140, boxH: text + PORTRAIT_TOP_H - 8 };
  return { boxW: style.wide ? 236 : BOX_W, boxH: text };
}

/** Šířka znaku popisku svatby (odhad pro rozvržení, písmo 10,5 bodu). */
const LABEL_CHAR = 5.6;

/** Nejdelší řádek popisku svatby (znaků), delší text se zalomí: strom na výšku a na šířku. */
export const labelChars = (horizontal: boolean) => (horizontal ? 30 : 18);
/** Víc řádků popisku se k boxu nevejde, místo dalšího řádku se popisek rozšíří. */
const LABEL_LINES = 4;

/**
 * Mezera mezi partnery, aby se vešel celý popisek svatby. Na výšku tak široká, jak je
 * potřeba pro nejdelší řádek (`labels`), na šířku podle počtu řádků.
 */
export function unionGap(style: BoxStyle, horizontal: boolean, labels?: string[][]): number | undefined {
  if (!style.wedding.some((l) => l.trim())) return undefined;
  if (horizontal) return 18 + 14 * Math.max(style.wedding.filter((l) => l.trim()).length, ...(labels ?? []).map((l) => l.length));
  if (!labels) return 120;
  const longest = Math.max(0, ...labels.flat().map((l) => l.length));
  return longest ? Math.ceil(longest * LABEL_CHAR) + 16 : undefined;
}

/** Nejmenší a největší šířka boxu při proměnné šířce. */
const AUTO_MIN = 96;
const AUTO_MAX = 420;

let measureCtx: CanvasRenderingContext2D | null | undefined;
let fontsAt = 0;
let fonts = { name: "system-ui, sans-serif", text: "system-ui, sans-serif" };
/** Šířka textu v bodech písmem boxu (TreeBox); bez plátna odhad podle počtu znaků. */
export function textWidth(text: string, bold: boolean, font?: TreeFont): number {
  if (measureCtx === undefined) measureCtx = typeof document === "undefined" ? null : document.createElement("canvas").getContext("2d");
  if (!measureCtx) return text.length * (bold ? 7.8 : 6.4);
  // písma podle motivu vzhledu (zjišťují se nejvýš jednou za sekundu)
  if (Date.now() - fontsAt > 1000) {
    const css = getComputedStyle(document.documentElement);
    fonts = {
      name: css.getPropertyValue("--font-name").trim() || fonts.name,
      text: css.getPropertyValue("--font").trim() || fonts.text,
    };
    fontsAt = Date.now();
  }
  const own = measuredFamily(font);
  if (own) measureCtx.font = `${bold ? "700 14px" : "12px"} ${own}, ${fonts.text}`;
  else measureCtx.font = bold ? `600 14px ${fonts.name}` : `12px ${fonts.text}`;
  return measureCtx.measureText(text).width * 1.04 + 2;
}

/**
 * Proměnná šířka boxů (jako v Ancestry 1): šířka boxu každé osoby podle
 * nejdelšího řádku jejích údajů. Bez proměnné šířky vrací undefined.
 */
export function autoWidths(people: PersonRef[], d: Details, style: BoxStyle): Map<number, number> | undefined {
  if (!style.auto) return undefined;
  const out = new Map<number, number>();
  for (const p of people) {
    const portrait = style.photo !== "none" && p.portrait !== null;
    const f = d.people.get(p.id);
    let w = 0;
    for (const l of style.lines) {
      const text = fillLine(l.text, (t) => personValue(p, f, t));
      if (text) w = Math.max(w, textWidth(text, !!l.bold, style.font));
    }
    const top = portraitOnTop(style);
    // text na střed: stejný okraj vlevo i vpravo
    const room = top ? w + 28 + 10 : w + textInset(portrait, false) + 10;
    out.set(p.id, Math.round(Math.min(AUTO_MAX, Math.max(top ? 72 : AUTO_MIN, room))));
  }
  return out;
}

const TOKEN = /\{([^{}]+)\}/g;

/**
 * Doplní údaje do řádku šablony. Řádek, ve kterém jsou jen prázdné údaje,
 * zůstane prázdný (žádné osamělé „* “). Text těsně před údaji, které jsou všechny
 * prázdné, zmizí s nimi: „* {narození} † {úmrtí}“ u žijící osoby dá „* 9.12.1981“
 * bez visícího křížku, „roz. {rodné příjmení}“ bez rodného příjmení nic.
 * Text se závorkami zůstává (prázdné závorky se uklidí zvlášť).
 */
export function fillLine(template: string, value: (token: string) => string): string {
  // střídavě text a název údaje: [text, údaj, text, údaj, …, text]
  const parts = template.split(TOKEN);
  const values: string[] = [];
  for (let i = 1; i < parts.length; i += 2) values.push(value(parts[i].trim()));
  if (!values.length) return template.trim();
  if (values.every((v) => !v)) return "";
  // skupina = text před údajem a za ním údaje oddělené jen mezerami nebo čárkou
  let text = "";
  let i = 0;
  while (i < values.length) {
    let end = i + 1;
    while (end < values.length && /^[\s,]*$/.test(parts[2 * end])) end++;
    const lead = parts[2 * i];
    const empty = values.slice(i, end).every((v) => !v);
    text += empty && !/[()[\]]/.test(lead) ? " " : lead;
    // oddělovač jen mezi vyplněnými údaji („† {úmrtí}, {místo}“ bez data: „† Praha“)
    let any = false;
    for (let k = i; k < end; k++) {
      if (!values[k]) continue;
      text += (any ? parts[2 * k] : "") + values[k];
      any = true;
    }
    i = end;
  }
  text += parts[parts.length - 1];
  return text
    .replace(/\s+/g, " ")
    .replace(/\s+([,)])/g, "$1")
    .replace(/\(\s*\)/g, "")
    .replace(/^[\s,]+|[\s,]+$/g, "");
}

export type Fields = Record<string, string>;

const csKey = new Map([...PERSON_TOKENS, ...CUSTOM_TOKENS, ...UNION_TOKENS].map((t) => [t.token, t.key]));
const csToken = new Map([...PERSON_TOKENS, ...CUSTOM_TOKENS, ...UNION_TOKENS].map((t) => [t.key, t.token]));

/** Názvy pojmenovaných vlastních údajů otevřeného rodokmenu (custom1 → „Doklady“). */
let customNames = new Map<string, string>();
/** Holé názvy vlastních údajů (bez čísla) pro šablony uložené pod názvem; stejný název = první údaj. */
let customRaw: { key: string; label: string }[] = [];

/**
 * Nastaví názvy vlastních údajů pro okno Vzhled boxů. Stejné názvy dostanou číslo údaje
 * („Doklady (1)“, „Doklady (2)“); název shodný s jiným údajem nebo se závorkami {} se nepoužije.
 * Vrací klíče pojmenovaných údajů.
 */
export function setCustomLabels(labels: string[]): string[] {
  const builtIn = new Set([...PERSON_TOKENS, ...UNION_TOKENS].flatMap((tk) => [tk.token, t().boxTokens[tk.key]]));
  const named = labels.map((l, i) => ({ key: `custom${i + 1}`, label: l.trim() })).filter((c) => c.label && !/[{}]/.test(c.label) && !builtIn.has(c.label));
  const count = (label: string) => named.filter((c) => c.label.toLocaleLowerCase() === label.toLocaleLowerCase()).length;
  customRaw = named;
  customNames = new Map(named.map((c) => [c.key, count(c.label) > 1 ? `${c.label} (${c.key.slice(6)})` : c.label]));
  return [...customNames.keys()];
}

/** Název údaje v jazyce programu (šablony se ukládají česky). */
export function tokenName(key: string): string {
  return customNames.get(key) ?? t().boxTokens[key] ?? csToken.get(key) ?? key;
}

/** Klíč údaje podle jeho názvu česky nebo v jazyce programu. */
function tokenKey(token: string): string | undefined {
  const k = csKey.get(token);
  if (k) return k;
  for (const [key, name] of customNames) if (name === token) return key;
  // šablona z verze 2.1.9 s názvem údaje; u stejně pojmenovaných údajů první z nich
  for (const c of customRaw) if (c.label === token) return c.key;
  for (const [key, name] of Object.entries(t().boxTokens)) if (name === token) return key;
  return undefined;
}

function mapTokens(text: string, to: (key: string) => string): string {
  return text.replace(TOKEN, (all, raw: string) => {
    const key = tokenKey(raw.trim());
    return key ? `{${to(key)}}` : all;
  });
}

/** Šablona s názvy údajů v jazyce programu (pro úpravy v okně). */
export function localizeStyle(style: BoxStyle): BoxStyle {
  return { ...style, lines: style.lines.map((l) => ({ ...l, text: mapTokens(l.text, tokenName) })), wedding: style.wedding.map((w) => mapTokens(w, tokenName)) };
}

/** Šablona s českými názvy údajů (tak se ukládá). */
export function canonicalStyle(style: BoxStyle): BoxStyle {
  const cs = (k: string) => csToken.get(k) ?? k;
  return { ...style, lines: style.lines.map((l) => ({ ...l, text: mapTokens(l.text, cs) })), wedding: style.wedding.map((w) => mapTokens(w, cs)) };
}

const personKey = { get: tokenKey };
const unionKey = { get: tokenKey };

/**
 * Příjmení do boxu. {příjmení} se řídí volbou Nastavení › Jména a příjmení › Jména žen (jako v Ancestry 1
 * „Zobrazovat rodné příjmení“), {rodné příjmení} a {příjmení po sňatku} jsou pevné a
 * {rodné (po sňatku)}, {po sňatku (rodné)} ukážou obě, druhé v závorce, jen když se liší.
 */
export function surnameValue(key: string, f: { surname?: string; birth_surname?: string; married_surname?: string }): string {
  const birth = f.birth_surname ?? "";
  const married = f.married_surname || f.surname || "";
  const both = (first: string, second: string) => (first && second && first !== second ? `${first} (${second})` : first || second);
  switch (key) {
    case "surname":
      return nameMode.birth ? birth || f.surname || "" : f.surname || birth;
    case "birth_married":
      return both(birth, married);
    case "married_birth":
      return both(married, birth);
    default:
      return f[key as "surname"] ?? "";
  }
}

/** Klíč vlastního údaje osoby v načtených údajích (box_details) podle jeho názvu. */
export function customKey(label: string): string {
  return `custom:${label.trim()}`;
}

const SURNAME_KEYS = new Set(["surname", "birth_married", "married_birth"]);

/** Hodnota údaje osoby; bez načtených údajů aspoň jméno a roky z odkazu na osobu. */
function personValue(p: PersonRef, f: Fields | undefined, token: string): string {
  const key = personKey.get(token);
  // šablona z verze, která ukládala vlastní údaj pod jeho názvem ({Doklady})
  if (!key) return f?.[customKey(token)] ?? "";
  if (key === "years") return years(p);
  if (f) return SURNAME_KEYS.has(key) ? surnameValue(key, f) : (f[key] ?? "");
  const [given, surname] = splitName(p.name, false);
  if (key === "given") return given;
  if (SURNAME_KEYS.has(key)) return surname;
  // muž bez rodného příjmení má rodné příjmení stejné jako příjmení (jako v Ancestry 1)
  if (key === "birth_surname") return p.sex === "Female" ? "" : surname;
  if (key === "birth") return p.birth ?? "";
  if (key === "death") return p.death ?? "";
  return "";
}

/** Hodnota jednoho údaje osoby (podle klíče) – pro ukázku v popisku čipu. */
export function tokenValue(p: PersonRef, f: Fields | undefined, key: string): string {
  return personValue(p, f, tokenName(key));
}

function cut(s: string, max: number): string {
  return s.length > max ? s.slice(0, Math.max(1, max - 1)) + "…" : s;
}

/** Zkrátí text (běžné písmo boxu) na šířku `room`. */
export function cutToWidth(text: string, room: number, font?: TreeFont): string {
  while (text.length > 1 && textWidth(text, false, font) > room) text = text.slice(0, -2) + "…";
  return text;
}

/** Řádky boxu osoby podle šablony, zkrácené na šířku boxu (`width`, jinak podle vzhledu). */
export function personLines(p: PersonRef, f: Fields | undefined, style: BoxStyle, width?: number): BoxLine[] {
  const portrait = style.photo !== "none" && p.portrait !== null;
  const top = portraitOnTop(style);
  const inset = textInset(portrait, top) + (top ? 14 : 0);
  // box s proměnnou šířkou je na text změřený, zkracuje se jen nad největší šířkou
  if (width !== undefined && style.auto) {
    const room = width - inset - 6;
    return style.lines.map((l) => {
      let text = fillLine(l.text, (t) => personValue(p, f, t));
      while (text.length > 1 && textWidth(text, !!l.bold, style.font) > room) text = text.slice(0, -2) + "…";
      return { text, bold: l.bold };
    });
  }
  const { boxW } = boxSize(style);
  const room = (width ?? boxW) - inset - 8;
  return style.lines.map((l) => {
    const text = fillLine(l.text, (t) => personValue(p, f, t));
    return { text: cut(text, Math.floor(room / (l.bold ? 7.8 : 6.4))), bold: l.bold };
  });
}

/**
 * Zalomí text na řádky nejvýš `max` znaků, nejdřív za čárkou (datum, místo, okres), a teprve
 * delší část mezi slovy. Slovo delší než řádek zůstane celé; čárka na konci řádku se vynechá.
 */
function wrap(text: string, max: number): string[] {
  const join = (parts: string[], sep: string) => {
    const lines: string[] = [];
    for (const part of parts) {
      const last = lines[lines.length - 1];
      if (last !== undefined && (last + sep + part).length <= max) lines[lines.length - 1] = last + sep + part;
      else lines.push(part);
    }
    return lines;
  };
  return join(text.split(", "), ", ").flatMap((l) => join(l.split(" "), " "));
}

/** Řádky popisku svatby, celé: dlouhé se zalomí po `maxChars` znacích. */
export function unionLines(f: Fields | undefined, style: BoxStyle, maxChars: number): string[] {
  const full = style.wedding.map((l) => fillLine(l, (t) => f?.[unionKey.get(t) ?? ""] ?? "")).filter((l) => l);
  const longest = Math.max(0, ...full.map((l) => l.length));
  let lines = full.flatMap((l) => wrap(l, maxChars));
  for (let max = maxChars + 4; lines.length > LABEL_LINES && max < longest + 4; max += 4) lines = full.flatMap((l) => wrap(l, max));
  return lines;
}

/** Načtené údaje osob a svazků (podle čísla), sdílené mezi vykresleními. */
export interface Details {
  people: Map<number, Fields>;
  unions: Map<number, Fields>;
}

export function emptyDetails(): Details {
  return { people: new Map(), unions: new Map() };
}

/** Dočte údaje, které ještě chybí. Vrací nový objekt, jen když se něco načetlo. */
export async function loadDetails(d: Details, people: number[], unions: number[]): Promise<Details> {
  const needP = [...new Set(people)].filter((id) => !d.people.has(id));
  const needU = [...new Set(unions)].filter((id) => !d.unions.has(id));
  if (!needP.length && !needU.length) return d;
  const [ps, us] = await Promise.all([
    needP.length ? invoke<{ id: number; fields: Fields }[]>("box_details", { ids: needP }) : [],
    needU.length ? invoke<{ id: number; fields: Fields }[]>("union_details", { ids: needU }) : [],
  ]);
  const next: Details = { people: new Map(d.people), unions: new Map(d.unions) };
  for (const p of ps) next.people.set(p.id, p.fields);
  for (const id of needP) if (!next.people.has(id)) next.people.set(id, {});
  for (const u of us) next.unions.set(u.id, u.fields);
  for (const id of needU) if (!next.unions.has(id)) next.unions.set(id, {});
  return next;
}

/** Potřebuje šablona údaje z rodokmenu (víc než jméno a roky)? */
export function needsDetails(style: BoxStyle): boolean {
  return style.lines.some((l) => [...l.text.matchAll(TOKEN)].some((m) => !["roky"].includes(m[1].trim())));
}

/** Doplní do rozvržení řádky boxů, popisky svateb a způsob zobrazení portrétů. */
/**
 * Pozadí boxu při střídání generací: `alt` = druhá barva (výchozí odstín podle motivu),
 * `genFill` = vlastní barva, liší-li se od přednastavené.
 */
function genLook(style: BoxStyle, gen: number | undefined): { alt?: boolean; genFill?: string } {
  if (!style.altGen || gen === undefined) return {};
  const i = Math.abs(gen) % 2;
  const own = style.altColors && style.altColors[i] !== ALT_DEFAULTS[i] ? style.altColors[i] : undefined;
  return { ...(i === 1 ? { alt: true } : {}), ...(own ? { genFill: own } : {}) };
}

export function decorate(layout: Layout, style: BoxStyle, d: Details): Layout {
  const horizontal = layout.orientation === "horizontal";
  return {
    ...layout,
    photo: style.photo,
    portraitTop: portraitOnTop(style),
    portraitShape: style.portraitShape,
    font: style.font,
    nodes: layout.nodes.map((n) => ({
      ...n,
      young: !!style.youngDead && !!diedYoung(n.person.id, style.youngDead),
      homeAncestor: !!style.homeAncestors && isHomeAncestor(n.person.id),
      ...genLook(style, n.gen),
      lines: personLines(n.person, d.people.get(n.person.id), style, n.w ?? layout.boxW),
    })),
    edges: layout.edges.map((e) =>
      e.union && e.family !== undefined && e.mid ? { ...e, label: unionLines(d.unions.get(e.family), style, labelChars(horizontal)) } : e,
    ),
  };
}

/** Počet bodů na řádek popisku svatby (pro rozvržení na obrazovce i v SVG). */
const LABEL_LINE = 13;

/**
 * Výška řádku `i` popisku svatby vůči bodu `mid` spojnice. Přes spojnici vedoucí napříč
 * (`across`, partneři vedle sebe) je víc řádků napůl nad a pod ní, jinak pod sebou.
 */
function labelY(e: { label?: string[]; badge?: number }, i: number, across: boolean, badgeR: number): number {
  const n = e.label?.length ?? 0;
  const bo = e.badge ? badgeR + 1 : 0;
  if (!across || n < 2) return 4 + 2 * bo + (i - (n - 1) / 2) * LABEL_LINE;
  const above = Math.ceil(n / 2);
  return i < above ? -5 - bo - (above - 1 - i) * LABEL_LINE : 13 + bo + (i - above) * LABEL_LINE;
}

/** Střed a účaří řádku `i` popisku svatby na ploše a šířka jeho podkladu. */
export function labelSpot(e: Pick<Edge, "label" | "badge" | "inward"> & { mid: [number, number] }, i: number, across: boolean, badgeR: number): { x: number; y: number; w: number } {
  const [x, y] = e.mid;
  const n = e.label?.length ?? 0;
  const w = (e.label?.[i].length ?? 0) * 5.6 + 8;
  if (!e.inward) return { x, y: y + labelY(e, i, across, badgeR), w };
  // spojnice pod boxy: celý popisek je od ní směrem k boxům, v mezeře mezi nimi
  const [dx, dy] = e.inward;
  if (dx) return { x: x + dx * (badgeR + 4 + w / 2), y: y + 4 + (i - (n - 1) / 2) * LABEL_LINE, w };
  return { x, y: y + (dy < 0 ? -6 - badgeR - (n - 1 - i) * LABEL_LINE : 14 + badgeR + i * LABEL_LINE), w };
}

/** Rozmístění portrétu a řádků v boxu osoby (obrazovka i tisk/export SVG). */
export interface BoxGeometry {
  /** Portrét: kruh, nebo obdélník se zaoblenými rohy. */
  image: { x: number; y: number; w: number; h: number; round: boolean } | null;
  textX: number;
  anchor: "start" | "middle";
  /** Účaří prvního řádku. */
  firstY: number;
}

export function boxGeometry(w: number, h: number, lineCount: number, portrait: boolean, top: boolean, shape?: PortraitShape): BoxGeometry {
  const textH = lineCount * 16 - 4;
  const round = shapeOfPortrait({ portraitTop: top, portraitShape: shape }) === "round";
  if (top) {
    // portrét nahoře uprostřed, řádky pod ním na střed boxu (bez portrétu svisle uprostřed)
    const area = portrait ? PORTRAIT_TOP_H - 6 : 0;
    return {
      image: !portrait ? null : round ? { x: w / 2 + 2 - 29, y: 9, w: 58, h: 58, round } : { x: w / 2 + 2 - 24, y: 9, w: 48, h: 58, round },
      textX: w / 2 + 2,
      anchor: "middle",
      firstY: area + (h - area - textH) / 2 + 9,
    };
  }
  return {
    image: !portrait ? null : round ? { x: 10, y: h / 2 - 20, w: 40, h: 40, round } : { x: 10, y: h / 2 - 24, w: 40, h: 48, round },
    textX: portrait ? 58 : 14,
    anchor: "start",
    firstY: (h - textH) / 2 + 9,
  };
}

/** Barvy značek opakovaných předků (ztráta předků), střídají se podle čísla skupiny. */
const DUP_COLORS = ["#d9480f", "#1c7ed6", "#2b8a3e", "#ae3ec9", "#e67700", "#0c8599", "#c2255c", "#5f3dc4"];
export function dupColor(n: number): string {
  return DUP_COLORS[(n - 1) % DUP_COLORS.length];
}
