// Scény videa. Každá scéna kreslí snímek v čase t (sekundy) v rozměrech videa
// (např. 1080 × 1920); náhled v okně jen zmenší měřítko plátna. Náhled i uložené
// video tak kreslí totéž.
import { convertFileSrc } from "@tauri-apps/api/core";
import { eventLabel, mediaUrl } from "$lib/labels";
import { focusOf } from "../portrait-focus/focus.svelte";
import { imageRect } from "../portrait-focus/geometry";
import { project } from "../map/mercator";
import { lifeSchedule, PHOTO_TIME, shownPhotos } from "./photos";
import { tx } from "./texts";
import { SIZES, type Concept, type Format, type JourneyStop, type VideoData, type VideoPerson } from "./types";

export interface Scene {
  duration: number;
  width: number;
  height: number;
  draw(g: CanvasRenderingContext2D, t: number): void;
  /** Obrázek ke sdílení: jeden hotový snímek s nadpisem místo animace. */
  still(g: CanvasRenderingContext2D): void;
}

export interface SceneInput {
  data: VideoData;
  concept: Concept;
  format: Format;
  title: string;
  signature: boolean;
  /** Smí se stáhnout mapové dlaždice (nastavení mapy). */
  online: boolean;
  /** Rodokmen roste k potomkům (osoba nahoře, děti pod ní). */
  descendants?: boolean;
  /** Životní příběh: vybrané fotky (null = automaticky). */
  photos?: number[] | null;
}

const C = {
  bg1: "#132a30",
  bg2: "#0b1418",
  ink: "#f4f1ea",
  mute: "#9fb2b0",
  dim: "#5f7a7c",
  line: "#3c5a60",
  male: "#86b8ec",
  female: "#f3a3bb",
  unknown: "#c9c3b5",
  branch: "#8fc4ab",
  acc: "#ff7a59",
};
const SERIF = '"Source Serif 4 Variable", "Source Serif 4", Georgia, serif';
const SANS = 'system-ui, -apple-system, "Segoe UI", sans-serif';

const clamp = (x: number, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const ease = (x: number) => 1 - (1 - clamp(x)) ** 3;
const lerp = (a: number, b: number, x: number) => a + (b - a) * x;
const sexColor = (p: { sex: string }) => (p.sex === "Male" ? C.male : p.sex === "Female" ? C.female : C.unknown);

/** Proč koncept nejde vytvořit (nebo null). */
export function emptyReason(d: VideoData, concept: Concept, descendants = false): string | null {
  if (concept === "tree" && descendants) return d.descendant_count === 0 ? tx().emptyDescendants : null;
  if (concept === "tree" && d.ancestor_count === 0) return tx().emptyTree;
  if (concept === "life" && d.life.length === 0) return tx().emptyLife;
  if (concept === "journey" && d.journey.length === 0) return tx().emptyJourney;
  if (concept === "anniversary" && !anniversary(d)) return tx().emptyAnniversary;
  return null;
}

/** Výchozí nadpis videa. */
export function defaultTitle(d: VideoData, concept: Concept, descendants = false): string {
  if (concept === "tree") return descendants ? tx().descTitle : tx().treeTitle;
  if (concept === "life") return d.person.name;
  if (concept === "journey") return tx().journeyTitle;
  if (concept === "anniversary") {
    const a = anniversary(d);
    return a ? tx().anniversaryTitle(a.years, a.kind, d.person.sex) : "";
  }
  return tx().factsTitle;
}

function loadImage(src: string): Promise<HTMLImageElement | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    const timer = setTimeout(() => resolve(null), 8000);
    img.onload = () => {
      clearTimeout(timer);
      resolve(img);
    };
    img.onerror = () => {
      clearTimeout(timer);
      resolve(null);
    };
    img.src = src;
  });
}

// ── pomůcky kreslení ──

type G = CanvasRenderingContext2D;

/** Barva pozadí v dané výšce (0–1) jako [r, g, b]. */
function groundAt(y: number): [number, number, number] {
  const a = [0x13, 0x2a, 0x30];
  const b = [0x0b, 0x14, 0x18];
  return [0, 1, 2].map((k) => Math.round(lerp(a[k], b[k], clamp(y)))) as [number, number, number];
}

function ground(g: G, w: number, h: number) {
  const gr = g.createLinearGradient(0, 0, 0, h);
  gr.addColorStop(0, C.bg1);
  gr.addColorStop(1, C.bg2);
  g.fillStyle = gr;
  g.fillRect(0, 0, w, h);
}

interface TextOpt {
  w?: number;
  f?: string;
  c?: string;
  a?: number;
  al?: CanvasTextAlign;
  max?: number;
}

function text(g: G, s: string, x: number, y: number, size: number, o: TextOpt = {}) {
  if (!s || (o.a ?? 1) <= 0) return;
  g.font = `${o.w ?? 600} ${size}px ${o.f ?? SANS}`;
  g.fillStyle = o.c ?? C.ink;
  g.globalAlpha = clamp(o.a ?? 1);
  g.textAlign = o.al ?? "center";
  g.textBaseline = "middle";
  g.fillText(s, x, y, o.max);
  g.globalAlpha = 1;
}

function fits(g: G, s: string, size: number, weight: number, family: string, width: number): boolean {
  g.font = `${weight} ${size}px ${family}`;
  return g.measureText(s).width <= width;
}

/** Text zalomený do řádků dané šířky (nejvýš `lines`). */
function wrap(g: G, s: string, size: number, weight: number, family: string, width: number, lines = 2): string[] {
  g.font = `${weight} ${size}px ${family}`;
  const out: string[] = [];
  let cur = "";
  for (const word of s.split(/\s+/)) {
    const next = cur ? `${cur} ${word}` : word;
    if (cur && g.measureText(next).width > width) {
      out.push(cur);
      cur = word;
    } else cur = next;
  }
  if (cur) out.push(cur);
  if (out.length > lines) {
    out.length = lines;
    out[lines - 1] += "…";
  }
  return out;
}

function intro(g: G, w: number, h: number, u: number, t: number, title: string, sub: string) {
  const a = clamp(t / 0.4) * clamp((2.5 - t) / 0.5);
  if (a <= 0) return;
  const lines = wrap(g, title, 6.4 * u, 700, SERIF, w * 0.86);
  lines.forEach((l, i) => text(g, l, w / 2, h * 0.1 + i * 7.4 * u, 6.4 * u, { f: SERIF, w: 700, a }));
  text(g, sub, w / 2, h * 0.1 + lines.length * 7.4 * u, 3.4 * u, { c: C.mute, a, w: 400, max: w * 0.9 });
}

function outro(g: G, w: number, h: number, u: number, t: number, D: number, big: string, small: string, signature: boolean) {
  const a = clamp((t - (D - 3.2)) / 0.6);
  if (a <= 0) return;
  g.fillStyle = `rgba(11,20,24,${0.84 * a})`;
  g.fillRect(0, 0, w, h);
  const lines = wrap(g, big, 6.8 * u, 700, SERIF, w * 0.86);
  const y0 = h * 0.46 - (lines.length - 1) * 3.8 * u;
  lines.forEach((l, i) => text(g, l, w / 2, y0 + i * 7.8 * u, 6.8 * u, { f: SERIF, w: 700, a }));
  text(g, small, w / 2, y0 + lines.length * 7.8 * u + 1 * u, 3.6 * u, { c: C.mute, a, w: 400, max: w * 0.9 });
  if (signature) text(g, tx().madeWith, w / 2, h - 5 * u, 2.6 * u, { c: C.mute, a: a * 0.85, w: 400 });
}

/** Podpis dole na obrázku ke sdílení. */
function signatureLine(g: G, w: number, h: number, u: number, on: boolean) {
  // na šířku do rohu, ať nepřekáží popiskům dole uprostřed
  if (!on) return;
  if (w >= h) text(g, tx().madeWith, w - 3 * u, h - 3 * u, 2.4 * u, { c: C.mute, w: 400, al: "right" });
  else text(g, tx().madeWith, w / 2, h - 4 * u, 2.4 * u, { c: C.mute, w: 400 });
}

function silhouette(g: G, x: number, y: number, r: number, img: HTMLImageElement | null, person: VideoPerson, ring: string) {
  g.save();
  g.beginPath();
  g.arc(x, y, r, 0, Math.PI * 2);
  g.clip();
  if (img) {
    const f = focusOf(person) ?? { x: 0.5, y: img.width < img.height ? 1 / 3 : 0.5, ratio: img.width / img.height };
    const full = imageRect({ x: x - r, y: y - r, w: 2 * r, h: 2 * r }, f);
    g.drawImage(img, full.x, full.y, full.w, full.h);
  } else {
    g.fillStyle = "#26404a";
    g.fillRect(x - r, y - r, 2 * r, 2 * r);
    g.fillStyle = "#5d7f86";
    g.beginPath();
    g.arc(x, y - r * 0.25, r * 0.36, 0, Math.PI * 2);
    g.fill();
    g.beginPath();
    g.ellipse(x, y + r * 0.62, r * 0.62, r * 0.45, 0, Math.PI, 0);
    g.fill();
  }
  g.restore();
  g.strokeStyle = ring;
  g.lineWidth = r * 0.07;
  g.beginPath();
  g.arc(x, y, r, 0, Math.PI * 2);
  g.stroke();
}

function photoCard(g: G, img: HTMLImageElement, cx: number, cy: number, maxW: number, maxH: number, a: number) {
  const s = Math.min(maxW / img.width, maxH / img.height);
  const w = img.width * s;
  const h = img.height * s;
  const pad = Math.min(w, h) * 0.04;
  g.globalAlpha = a;
  g.fillStyle = "#f4f1ea";
  g.fillRect(cx - w / 2 - pad, cy - h / 2 - pad, w + 2 * pad, h + 2 * pad);
  g.drawImage(img, cx - w / 2, cy - h / 2, w, h);
  g.globalAlpha = 1;
}

// ── A: rodokmen roste ──

async function treeScene(i: SceneInput): Promise<Scene> {
  const [W, H] = SIZES[i.format];
  const u = Math.min(W, H) / 100;
  const d = i.data;
  const rows: (VideoPerson | null)[][] = [[d.person], ...d.ancestors];
  const G = rows.length - 1;
  const per = G > 5 ? 1.5 : 1.9;
  /** Jak dlouho roste generace k: vzdálené generace (tečky bez jmen) rychleji, ať video není dlouhé. */
  const dur = (k: number) => (k <= 6 ? per : 0.75);
  const starts = [0, 2.6];
  for (let k = 2; k <= G + 1; k++) starts.push(starts[k - 1] + dur(k - 1));
  const start = (k: number) => starts[k];
  const growEnd = start(G) + 1.6;
  const D = growEnd + 4.2;
  const land = W > H;
  const top = H * (land ? 0.19 : 0.2);
  const bot = H * 0.85;
  const step = G ? (bot - top) / G : 0;
  const m = W * 0.04;
  const pos = rows.map((row, k) => row.map((_, j) => [m + ((j + 0.5) * (W - 2 * m)) / row.length, bot - k * step]));
  const portrait = d.person.portrait ? await loadImage(mediaUrl(d.person.portrait)) : null;

  const births = rows.flat().filter((p): p is VideoPerson => !!p && p.birth !== null).map((p) => p.birth!);
  const minYear = births.length ? Math.min(...births) : null;
  const firstYear = d.person.birth ?? (births.length ? Math.max(...births) : null);
  // nejstarší rok narození v každé generaci (pro letopočet nahoře)
  const rowYear: number[] = [];
  rows.forEach((row, k) => {
    const ys = row.filter((p): p is VideoPerson => !!p && p.birth !== null).map((p) => p.birth!);
    rowYear.push(ys.length ? Math.min(...ys, k ? rowYear[k - 1] : Infinity) : k ? rowYear[k - 1] : (firstYear ?? 0));
  });
  if (firstYear !== null) rowYear[0] = firstYear;
  const sizes = [3.6, 3.0, 2.4, 1.95, 1.6, 1.4];
  // 9.–12. generace jen jako menší barevné tečky (jména se tam nevejdou)
  const radius = [3.2, 2.6, 2.1, 1.5, 1.05, 0.8, 0.6, 0.5, 0.4, 0.34, 0.28, 0.24, 0.2];

  // popisky se počítají jednou (měření textu je drahé)
  type Label = { lines: string[]; year: string; size: number } | null;
  let labels: Label[][] | null = null;
  const makeLabels = (g: G) =>
    rows.map((row, k) => {
      const out: Label[] = row.map((p) => {
        const size = sizes[k] !== undefined ? sizes[k] * u : 0;
        if (!p || !size) return null;
        const slot = (W - 2 * m) / row.length - 0.6 * u;
        const year = p.birth !== null ? String(p.birth) : "";
        const fam = k < 2 ? SERIF : SANS;
        const wgt = k < 2 ? 700 : 600;
        const parts = p.name.split(" ");
        const surname = parts.length > 1 ? parts[parts.length - 1] : p.name;
        const given = parts.slice(0, -1).join(" ");
        // vzdálenější generace jen příjmením, ať je řada jednotná
        if (k >= 3) return fits(g, surname, size, wgt, fam, slot) ? { lines: [surname], year, size } : null;
        if (fits(g, p.name, size, wgt, fam, slot)) return { lines: [p.name], year, size };
        if (given && fits(g, given, size, wgt, fam, slot) && fits(g, surname, size, wgt, fam, slot))
          return { lines: [given, surname], year, size };
        return fits(g, surname, size, wgt, fam, slot) ? { lines: [surname], year, size } : null;
      });
      // řada, kde se většina jmen nevejde, zůstane bez popisků
      const people = row.filter(Boolean).length;
      return out.filter(Boolean).length < people * 0.7 ? out.map(() => null) : out;
    });

  return {
    duration: D,
    width: W,
    height: H,
    draw: (g, t) => paint(g, t, false),
    still: (g) => paint(g, growEnd + 0.4, true),
  };

  function paint(g: G, t: number, still: boolean) {
      ground(g, W, H);
      labels ??= makeLabels(g);
      if (!still && firstYear !== null && minYear !== null && t > 2.6) {
        // letopočet dojde k nejstaršímu narození v právě rostoucí generaci
        let k = 1;
        while (k < G && t >= start(k + 1)) k++;
        const p = ease((t - start(k)) / (dur(k) * 0.9));
        const yr = Math.round(lerp(rowYear[k - 1], rowYear[k], p));
        text(g, String(yr), W / 2, H * 0.08, 7.5 * u, { f: SERIF, w: 700, c: C.acc, a: (t - 2.6) / 0.4 });
      }
      // větve
      for (let k = 1; k <= G; k++) {
        const p = ease((t - start(k)) / Math.min(1.1, dur(k) * 1.2));
        if (p <= 0) continue;
        g.strokeStyle = C.branch;
        g.lineWidth = k > 8 ? 1 : Math.max(1.5, u * (0.75 - k * 0.08));
        g.globalAlpha = 0.85;
        rows[k].forEach((person, j) => {
          if (!person) return;
          const [x, y] = pos[k][j];
          const [cx, cy] = pos[k - 1][j >> 1];
          const ex = lerp(cx, x, p);
          const ey = lerp(cy, y, p);
          g.beginPath();
          g.moveTo(cx, cy);
          g.bezierCurveTo(cx, lerp(cy, ey, 0.55), ex, lerp(cy, ey, 0.45), ex, ey);
          g.stroke();
        });
        g.globalAlpha = 1;
      }
      // osoby
      rows.forEach((row, k) => {
        const a = clamp((t - (k ? start(k) + Math.min(0.9, dur(k)) : 0.8)) / 0.5);
        if (a <= 0) return;
        const r = u * (radius[k] ?? 0.4);
        row.forEach((p, j) => {
          if (!p) return;
          const [x, y] = pos[k][j];
          if (k === 0) {
            silhouette(g, x, y - r * 1.2, r * 2.4 * (0.7 + 0.3 * a), portrait, d.person, sexColor(p));
          } else {
            g.globalAlpha = a;
            g.fillStyle = sexColor(p);
            g.beginPath();
            g.arc(x, y, r * (0.6 + 0.4 * a), 0, Math.PI * 2);
            g.fill();
            g.globalAlpha = 1;
          }
          const l = labels![k][j];
          if (!l) return;
          let ly = k === 0 ? y + r * 1.6 + l.size : y + r + l.size * 0.85;
          for (const line of l.lines) {
            text(g, line, x, ly, l.size, { a, f: k < 2 ? SERIF : SANS, w: k < 2 ? 700 : 600 });
            ly += l.size * 1.12;
          }
          text(g, l.year, x, ly, l.size * 0.85, { a, c: C.mute, w: 400 });
        });
      });
      if (still) {
        intro(g, W, H, u, 1, i.title, tx().treeOutro(G, d.ancestor_count));
        signatureLine(g, W, H, u, i.signature);
        return;
      }
      intro(g, W, H, u, t, i.title, tx().ancestorsOf(d.person.name));
      outro(g, W, H, u, t, D, tx().treeOutro(G, d.ancestor_count), minYear !== null ? tx().oldestRecord(minYear) : "", i.signature);
  }
}

/** Rodokmen roste k potomkům: osoba nahoře, pod ní postupně děti, vnoučata …, letopočet běží k dnešku. */
async function descendantsScene(i: SceneInput): Promise<Scene> {
  const [W, H] = SIZES[i.format];
  const u = Math.min(W, H) / 100;
  const d = i.data;
  type Node = { p: VideoPerson; parent: number };
  const rows: Node[][] = [[{ p: d.person, parent: -1 }], ...d.descendants.map((r) => r.map((x) => ({ p: x.person, parent: x.parent })))];
  const G = rows.length - 1;
  const per = G > 5 ? 1.5 : 1.9;
  const dur = (k: number) => (k <= 6 ? per : 0.75);
  const starts = [0, 2.6];
  for (let k = 2; k <= G + 1; k++) starts.push(starts[k - 1] + dur(k - 1));
  const start = (k: number) => starts[k];
  const growEnd = start(G) + 1.6;
  const D = growEnd + 4.2;
  const land = W > H;
  const m = W * 0.04;
  const radius = [3.2, 2.6, 2.1, 1.5, 1.05, 0.8, 0.6, 0.5, 0.4, 0.34, 0.28, 0.24, 0.2];
  const sizes = [3.6, 3.0, 2.4, 1.95, 1.6, 1.4];

  // šířka větve podle počtu potomků na jejím konci, ať se větve nekříží
  const weight: number[][] = rows.map((r) => r.map(() => 1));
  for (let k = G - 1; k >= 0; k--) {
    const sum = rows[k].map(() => 0);
    rows[k + 1].forEach((n, j) => (sum[n.parent] += weight[k + 1][j]));
    weight[k] = sum.map((x) => Math.max(1, x));
  }
  const span: [number, number][][] = [[[m, W - m]]];
  for (let k = 1; k <= G; k++) {
    const used = rows[k - 1].map(() => 0);
    span.push(
      rows[k].map((n, j) => {
        const [a, b] = span[k - 1][n.parent];
        const total = weight[k - 1][n.parent];
        const x0 = a + ((b - a) * used[n.parent]) / total;
        used[n.parent] += weight[k][j];
        return [x0, a + ((b - a) * used[n.parent]) / total] as [number, number];
      }),
    );
  }
  const r0 = u * radius[0];
  const rootY = H * (land ? 0.19 : 0.2) + r0 * 2.4;
  const firstY = rootY + r0 * 1.6 + sizes[0] * u * 4.4;
  const bot = H * 0.86;
  const step = G > 1 ? (bot - firstY) / (G - 1) : 0;
  const pos = rows.map((row, k) => row.map((_, j) => [(span[k][j][0] + span[k][j][1]) / 2, k === 0 ? rootY : firstY + (k - 1) * step]));
  const rad = (k: number, j: number) => Math.min(u * (radius[k] ?? 0.2), (span[k][j][1] - span[k][j][0]) * 0.4);
  const portrait = d.person.portrait ? await loadImage(mediaUrl(d.person.portrait)) : null;

  const births = rows.flat().filter((n) => n.p.birth !== null).map((n) => n.p.birth!);
  const maxYear = births.length ? Math.max(...births) : null;
  // nejmladší rok narození do každé generace (pro letopočet nahoře)
  const rowYear: number[] = [];
  rows.forEach((row, k) => {
    const ys = row.filter((n) => n.p.birth !== null).map((n) => n.p.birth!);
    const prev = k ? rowYear[k - 1] : (d.person.birth ?? (births.length ? Math.min(...births) : 0));
    rowYear.push(Math.max(prev, ...ys));
  });

  type Label = { lines: string[]; year: string; size: number } | null;
  let labels: Label[][] | null = null;
  const makeLabels = (g: G) =>
    rows.map((row, k) => {
      const out: Label[] = row.map((n, j) => {
        const p = n.p;
        const size = sizes[k] !== undefined ? sizes[k] * u : 0;
        if (!size) return null;
        const slot = span[k][j][1] - span[k][j][0] - 0.6 * u;
        const year = p.birth !== null ? String(p.birth) : "";
        const fam = k < 2 ? SERIF : SANS;
        const wgt = k < 2 ? 700 : 600;
        const parts = p.name.split(" ");
        const surname = parts.length > 1 ? parts[parts.length - 1] : p.name;
        const given = parts.slice(0, -1).join(" ") || p.name;
        // u potomků se příjmení opakuje, vzdálenější generace proto jen křestním jménem
        if (k >= 2) return fits(g, given, size, wgt, fam, slot) ? { lines: [given], year, size } : null;
        if (fits(g, p.name, size, wgt, fam, slot)) return { lines: [p.name], year, size };
        if (given !== p.name && fits(g, given, size, wgt, fam, slot) && fits(g, surname, size, wgt, fam, slot))
          return { lines: [given, surname], year, size };
        return fits(g, given, size, wgt, fam, slot) ? { lines: [given], year, size } : null;
      });
      return out.filter(Boolean).length < row.length * 0.7 ? out.map(() => null) : out;
    });

  return {
    duration: D,
    width: W,
    height: H,
    draw: (g, t) => paint(g, t, false),
    still: (g) => paint(g, growEnd + 0.4, true),
  };

  function paint(g: G, t: number, still: boolean) {
    ground(g, W, H);
    labels ??= makeLabels(g);
    if (!still && maxYear !== null && t > 2.6 && G > 0) {
      let k = 1;
      while (k < G && t >= start(k + 1)) k++;
      const p = ease((t - start(k)) / (dur(k) * 0.9));
      const yr = Math.round(lerp(rowYear[k - 1], rowYear[k], p));
      text(g, String(yr), W / 2, H * 0.08, 7.5 * u, { f: SERIF, w: 700, c: C.acc, a: (t - 2.6) / 0.4 });
    }
    // větve od rodiče dolů k dětem
    for (let k = 1; k <= G; k++) {
      const p = ease((t - start(k)) / Math.min(1.1, dur(k) * 1.2));
      if (p <= 0) continue;
      g.strokeStyle = C.branch;
      g.lineWidth = k > 8 ? 1 : Math.max(1.5, u * (0.75 - k * 0.08));
      g.globalAlpha = k > 4 ? 0.55 : 0.85;
      rows[k].forEach((n, j) => {
        const [x, y] = pos[k][j];
        const [cx, cy0] = pos[k - 1][n.parent];
        // od osoby větve vycházejí až pod jejím jménem a rokem
        const cy = k === 1 ? cy0 + r0 * 1.6 + sizes[0] * u * 2.9 : cy0;
        const ex = lerp(cx, x, p);
        const ey = lerp(cy, y, p);
        g.beginPath();
        g.moveTo(cx, cy);
        g.bezierCurveTo(cx, lerp(cy, ey, 0.55), ex, lerp(cy, ey, 0.45), ex, ey);
        g.stroke();
      });
      g.globalAlpha = 1;
    }
    // osoby
    rows.forEach((row, k) => {
      const a = clamp((t - (k ? start(k) + Math.min(0.9, dur(k)) : 0.8)) / 0.5);
      if (a <= 0) return;
      row.forEach((n, j) => {
        const p = n.p;
        const [x, y] = pos[k][j];
        const r = rad(k, j);
        if (k === 0) {
          silhouette(g, x, y - r * 1.2, r * 2.4 * (0.7 + 0.3 * a), portrait, d.person, sexColor(p));
        } else {
          g.globalAlpha = a;
          g.fillStyle = sexColor(p);
          g.beginPath();
          g.arc(x, y, r * (0.6 + 0.4 * a), 0, Math.PI * 2);
          g.fill();
          g.globalAlpha = 1;
        }
        const l = labels![k][j];
        if (!l) return;
        let ly = k === 0 ? y + r * 1.6 + l.size : y + r + l.size * 0.85;
        for (const line of l.lines) {
          text(g, line, x, ly, l.size, { a, f: k < 2 ? SERIF : SANS, w: k < 2 ? 700 : 600 });
          ly += l.size * 1.12;
        }
        text(g, l.year, x, ly, l.size * 0.85, { a, c: C.mute, w: 400 });
      });
    });
    const count = d.descendant_count;
    if (still) {
      intro(g, W, H, u, 1, i.title, tx().descOutro(G, count));
      signatureLine(g, W, H, u, i.signature);
      return;
    }
    intro(g, W, H, u, t, i.title, tx().descendantsOf(d.person.name));
    outro(g, W, H, u, t, D, tx().descOutro(G, count), maxYear !== null ? tx().newestRecord(maxYear) : "", i.signature);
  }
}

// ── B: životní příběh ──

async function lifeScene(i: SceneInput): Promise<Scene> {
  const [W, H] = SIZES[i.format];
  const u = Math.min(W, H) / 100;
  const d = i.data;
  const items = d.life;
  const land = W > H;
  const portrait = d.person.portrait ? await loadImage(mediaUrl(d.person.portrait)) : null;
  const first = items[0].year;
  const last = items[items.length - 1].year;
  // fotky: s rokem v době života, bez roku rozložené rovnoměrně
  const photos: { img: HTMLImageElement; year: number }[] = [];
  const picked = i.photos ?? null;
  const shown = shownPhotos(d.photos, picked);
  const undated = (picked ? shown : d.photos).filter((p) => p.year === null || p.year < first || p.year > last);
  for (const [n, p] of shown.entries()) {
    const img = await loadImage(mediaUrl(p.id));
    if (!img) continue;
    const k = undated.indexOf(p);
    const year = k >= 0 ? Math.round(lerp(first, last, (k + 1) / (undated.length + 1))) : p.year!;
    photos.push({ img, year: year + n * 0.001 });
  }
  photos.sort((a, b) => a.year - b.year);

  // čas: každá událost má svůj díl, rok mezi nimi plyne plynule
  // (vybrané fotky ho prodlouží, aby se stihly ukázat všechny)
  const slot = clamp(16 / items.length, 1.1, 2.2);
  const t0 = 2.6;
  const keys = items.map((it) => it.year);
  const plan = picked ? lifeSchedule(keys, photos.map((p) => p.year), slot, t0) : null;
  const D = (plan ? plan.end : t0 + items.length * slot) + 4.2;
  /** Body, mezi kterými běží letopočet: události a vybrané fotky. */
  const points = (plan ? [...plan.events.map((t, k) => [t, keys[k]]), ...plan.photos.map((t, k) => [t, photos[k].year])] : keys.map((y, k) => [t0 + k * slot, y])).sort(
    (a, b) => a[0] - b[0],
  );
  const yearAt = (t: number) => {
    if (t <= t0) return first - 1 + clamp((t - t0) / slot + 1);
    const k = points.findLastIndex((p) => p[0] <= t);
    const [at, year] = points[k];
    if (k === points.length - 1) return last + 0.5 * clamp((t - at) / slot);
    const [until, next] = points[k + 1];
    return lerp(year, next, ease((t - at) / (until - at) / 0.8));
  };
  const lineX = land ? W * 0.46 : W * 0.2;
  const rowH = u * (land ? 11 : 12);
  const anchor = H * (land ? 0.6 : 0.78);
  // pořadí právě přidané události (desetinné); v dílu prodlouženém fotkami seznam uprostřed počká
  const pos = (t: number) => {
    if (!plan || t <= t0) return (t - t0) / slot;
    if (t >= plan.end) return items.length + (t - plan.end) / slot;
    const k = plan.events.findLastIndex((e) => e <= t);
    const since = (t - plan.events[k]) / slot;
    const left = ((plan.events[k + 1] ?? plan.end) - t) / slot;
    return k + Math.max(Math.min(since, 0.5), 1 - left);
  };
  const px = land ? W * 0.2 : W * 0.5;
  const py = land ? H * 0.4 : H * 0.2;
  const pr = u * (land ? 14 : 11);
  const birth = d.person.birth;
  const children = items.filter((it) => it.kind === "child").length;
  const years = birth !== null && d.person.death !== null ? `${birth}–${d.person.death}` : "";

  return {
    duration: D,
    width: W,
    height: H,
    draw: (g, t) => paint(g, t, false),
    still: (g) => paint(g, D - 3.3, true),
  };

  function paint(g: G, t: number, still: boolean) {
      ground(g, W, H);
      const cur = yearAt(t);
      silhouette(g, px, py, pr, portrait, d.person, sexColor(d.person));
      text(g, d.person.name, px, py + pr + 4.5 * u, 4.6 * u, { f: SERIF, w: 700, max: land ? W * 0.36 : W * 0.9 });
      const shownYear = Math.floor(Math.min(Math.max(cur, first), last));
      const age = birth !== null && cur >= birth ? tx().age(Math.max(0, shownYear - birth)) : "";
      if (still) {
        if (years) text(g, years, px, py + pr + 10 * u, 3.4 * u, { c: C.mute, w: 400 });
      } else if (t > 0.3) {
        if (land) {
          text(g, String(shownYear), px, py + pr + 13 * u, 9 * u, { f: SERIF, w: 700, c: C.acc });
          text(g, age, px, py + pr + 20 * u, 3.4 * u, { c: C.mute, w: 400 });
        } else {
          text(g, String(shownYear), W * 0.9, H * 0.06, 6 * u, { f: SERIF, w: 700, c: C.acc, al: "right" });
          text(g, age, W * 0.9, H * 0.06 + 5.5 * u, 3 * u, { c: C.mute, w: 400, al: "right" });
        }
      }
      // osa
      g.save();
      g.beginPath();
      g.rect(0, land ? 0 : py + pr + 9 * u, W, H);
      g.clip();
      g.strokeStyle = C.line;
      g.lineWidth = u * 0.4;
      g.beginPath();
      g.moveTo(lineX, 0);
      g.lineTo(lineX, H);
      g.stroke();
      // události jako řádky pod sebou; seznam plyne nahoru, nová událost vjede zprava
      const x = pos(t);
      const scroll = Math.max(0, Math.floor(x)) + ease(clamp(x - Math.floor(x)) / 0.5) - 1;
      const textW = land ? W * 0.48 : W * 0.72;
      // obrázek: celý seznam (nebo jeho konec, když se nevejde) uprostřed volného místa
      const areaTop = land ? 6 * u : py + pr + 15 * u;
      const areaBot = H - 8 * u;
      const stillRow = clamp((areaBot - areaTop) / items.length, rowH * 0.75, rowH);
      const fitN = Math.max(1, Math.floor((areaBot - areaTop) / stillRow));
      const skip = Math.max(0, items.length - fitN);
      const stillY = (k: number) => (areaTop + areaBot) / 2 + (k - skip - (items.length - skip - 1) / 2) * stillRow;
      items.forEach((it, k) => {
        const a = still ? (k < skip ? 0 : 1) : clamp((x - k + 0.2) / 0.5);
        if (a <= 0) return;
        const yy = still ? stillY(k) : anchor + (k - Math.max(0, scroll)) * rowH;
        if (yy < -rowH || yy > H + rowH) return;
        const fade = still ? 1 : clamp(1 - (anchor - yy) / (H * 0.5));
        const own = it.kind !== "child" && it.kind !== "relative";
        const death = it.kind === "death" || it.kind === "burial";
        g.globalAlpha = fade * a;
        g.fillStyle = own ? (death ? C.mute : C.acc) : C.branch;
        g.beginPath();
        g.arc(lineX, yy, u * (own ? 1.6 : 1.2), 0, Math.PI * 2);
        g.fill();
        g.globalAlpha = 1;
        text(g, String(it.year), lineX - 3 * u, yy, 3 * u, { c: C.mute, al: "right", w: 600, a: a * fade });
        const fs = (own ? 4.4 : 3.8) * u * (land ? 0.85 : 1);
        const tx0 = lineX + 3.5 * u + (1 - a) * 8 * u;
        const lines = wrap(g, it.text, fs, own ? 600 : 400, SANS, textW, 1);
        text(g, lines[0], tx0, yy - (it.detail ? fs * 0.4 : 0), fs, { al: "left", a: a * fade, c: own ? C.ink : "#cfe3da", w: own ? 600 : 400 });
        if (it.detail) text(g, it.detail, tx0, yy + fs * 0.75, fs * 0.72, { al: "left", a: a * fade, c: C.mute, w: 400, max: textW });
      });
      g.restore();
      // fotky kolem roku, ke kterému patří
      for (const [k, p] of photos.entries()) {
        const from = plan?.photos[k] ?? 0;
        const until = Math.min(plan?.photos[k + 1] ?? D, from + 2 * PHOTO_TIME);
        const a = plan
          ? clamp((t - from) / 0.3) * clamp((until + 0.3 - t) / 0.3)
          : clamp((cur - p.year + 0.6) / 0.6) * clamp((p.year + 3 - cur) / 0.8);
        if (a <= 0) continue;
        if (land) photoCard(g, p.img, W * 0.82, H * 0.5, W * 0.26, H * 0.6, a);
        else photoCard(g, p.img, W * 0.64, H * 0.44, W * 0.5, H * 0.24, a);
      }
      if (still) {
        signatureLine(g, W, H, u, i.signature);
        return;
      }
      outro(g, W, H, u, t, D, years ? `${d.person.name} · ${years}` : d.person.name, tx().lifeOutro(children), i.signature);
  }
}

// ── C: cesta rodiny ──

/** Nejvíc zastávek ve videu (víc by se nestihlo). */
const MAX_STOPS = 16;

/** Zastávka ve videu: kam se kdo dostal a odkud (místo, ze kterého vede oblouk). */
export interface Leg extends JourneyStop {
  src: { place: string; lat: number; lon: number } | null;
}

/**
 * Zastávky, které video ukáže. Přednost má stěhování (každá dvojice míst
 * jen poprvé); bez něj aspoň každé místo jednou. U velkého rodokmenu rovnoměrný výběr.
 */
export function keyStops(all: JourneyStop[]): Leg[] {
  const legs: Leg[] = [];
  const pairs = new Set<string>();
  for (const s of all) {
    if (s.from === null) continue;
    const f = all[s.from];
    const key = `${f.place}\u0000${s.place}`;
    if (pairs.has(key)) continue;
    pairs.add(key);
    legs.push({ ...s, src: { place: f.place, lat: f.lat, lon: f.lon } });
  }
  if (!legs.length) {
    const seen = new Set<string>();
    for (const s of all) {
      if (seen.has(s.place)) continue;
      seen.add(s.place);
      legs.push({ ...s, src: null });
    }
  }
  if (legs.length <= MAX_STOPS) return legs;
  const n = legs.length;
  return Array.from({ length: MAX_STOPS }, (_, j) => legs[Math.round((j * (n - 1)) / (MAX_STOPS - 1))]);
}

interface Tile {
  img: HTMLImageElement;
  x: number;
  y: number;
}

async function journeyScene(i: SceneInput): Promise<Scene> {
  const [W, H] = SIZES[i.format];
  const u = Math.min(W, H) / 100;
  const stops = keyStops(i.data.journey);
  const land = W > H;
  // výřez mapy
  const box = land ? { x: 0, y: H * 0.13, w: W, h: H * 0.72 } : { x: 0, y: H * 0.2, w: W, h: H * 0.56 };
  const all = stops.flatMap((s) => (s.src ? [s, s.src] : [s]));
  const lats = all.map((s) => s.lat);
  const lons = all.map((s) => s.lon);
  const pad = 0.16;
  let z = 12;
  for (; z > 2; z -= 0.25) {
    const a = project(Math.max(...lats), Math.min(...lons), z);
    const b = project(Math.min(...lats), Math.max(...lons), z);
    if (b[0] - a[0] <= box.w * (1 - 2 * pad) && b[1] - a[1] <= box.h * (1 - 2 * pad)) break;
  }
  z = Math.min(z, 9);
  const c0 = project((Math.max(...lats) + Math.min(...lats)) / 2, 0, z)[1];
  const c1 = project(0, (Math.max(...lons) + Math.min(...lons)) / 2, z)[0];
  const ox = box.x + box.w / 2 - c1;
  const oy = box.y + box.h / 2 - c0;
  const P = (s: { lat: number; lon: number }) => {
    const [x, y] = project(s.lat, s.lon, z);
    return [x + ox, y + oy];
  };

  // dlaždice OpenStreetMap (stejné jako mapa v programu), přes ně tmavý závoj
  const tiles: Tile[] = [];
  if (i.online) {
    const zi = Math.max(2, Math.min(12, Math.floor(z)));
    const k = 2 ** (z - zi);
    const size = 256 * k;
    const x0 = Math.floor((box.x - ox) / size);
    const x1 = Math.floor((box.x + box.w - ox) / size);
    const y0 = Math.max(0, Math.floor((box.y - oy) / size));
    const y1 = Math.min(2 ** zi - 1, Math.floor((box.y + box.h - oy) / size));
    const jobs: Promise<void>[] = [];
    for (let tx_ = x0; tx_ <= x1; tx_++)
      for (let ty = y0; ty <= y1; ty++) {
        const n = 2 ** zi;
        const wx = ((tx_ % n) + n) % n;
        jobs.push(
          loadImage(convertFileSrc(`${zi}-${wx}-${ty}`, "maptile")).then((img) => {
            if (img) tiles.push({ img, x: tx_ * size + ox, y: ty * size + oy });
          }),
        );
      }
    if (jobs.length <= 80) await Promise.all(jobs);
  }
  const tileSize = tiles.length ? 256 * 2 ** (z - Math.max(2, Math.min(12, Math.floor(z)))) : 0;

  const slot = clamp(15 / stops.length, 0.9, 2.2);
  const t0 = 2.7;
  const D = t0 + stops.length * slot + 4.4;
  const progress = (t: number) => (t - t0) / slot; // index zastávky (desetinný)
  const firstYear = stops[0].year;
  const lastYear = stops[stops.length - 1].year;
  const pts = stops.map(P);
  const srcPts = stops.map((s) => (s.src ? P(s.src) : null));
  // místa v pořadí, jak se rozsvěcují; popisek jen tam, kde se nepřekrývá s jiným
  const places: { name: string; x: number; y: number; at: number; label: boolean }[] = [];
  {
    const taken: [number, number, number, number][] = [];
    const fs = 2.8 * u;
    const ctx = document.createElement("canvas").getContext("2d")!;
    ctx.font = `600 ${fs}px ${SANS}`;
    const add = (name: string, [x, y]: number[], at: number) => {
      if (places.some((p) => p.name === name)) return;
      const w = ctx.measureText(name).width;
      const r: [number, number, number, number] = [x - w / 2, y - 3 * u - fs / 2, x + w / 2, y - 3 * u + fs / 2];
      const clash = taken.some((o) => r[0] < o[2] && r[2] > o[0] && r[1] < o[3] && r[3] > o[1]);
      if (!clash) taken.push(r);
      places.push({ name, x, y, at, label: !clash });
    };
    stops.forEach((s, k) => {
      if (s.src) add(s.src.place, srcPts[k]!, k - 0.01);
      add(s.place, pts[k], k + (s.src ? 0.5 : 0));
    });
  }
  const placesCount = places.length;

  const arc = (g: G, a: number[], b: number[], p: number) => {
    const mx = (a[0] + b[0]) / 2;
    const my = Math.min(a[1], b[1]) - Math.hypot(b[0] - a[0], b[1] - a[1]) * 0.3;
    g.beginPath();
    g.moveTo(a[0], a[1]);
    const n = 30;
    for (let k = 1; k <= n * p; k++) {
      const q = k / n;
      g.lineTo((1 - q) ** 2 * a[0] + 2 * (1 - q) * q * mx + q * q * b[0], (1 - q) ** 2 * a[1] + 2 * (1 - q) * q * my + q * q * b[1]);
    }
    g.stroke();
  };

  const caption = (s: JourneyStop) => `${eventLabel(s.kind)} · ${s.name}`;

  return {
    duration: D,
    width: W,
    height: H,
    draw: (g, t) => paint(g, t, false),
    still: (g) => paint(g, D - 3.3, true),
  };

  function paint(g: G, t: number, still: boolean) {
      ground(g, W, H);
      g.save();
      g.beginPath();
      g.rect(box.x, box.y, box.w, box.h);
      g.clip();
      if (tiles.length) {
        for (const tl of tiles) g.drawImage(tl.img, tl.x, tl.y, tileSize + 0.5, tileSize + 0.5);
        g.fillStyle = "rgba(14,32,37,0.62)";
        g.fillRect(box.x, box.y, box.w, box.h);
      } else {
        // bez mapy aspoň rovnoběžky a poledníky
        g.strokeStyle = "rgba(143,196,171,0.12)";
        g.lineWidth = u * 0.15;
        for (let x = box.x; x < box.x + box.w; x += 8 * u) {
          g.beginPath();
          g.moveTo(x, box.y);
          g.lineTo(x, box.y + box.h);
          g.stroke();
        }
        for (let y = box.y; y < box.y + box.h; y += 8 * u) {
          g.beginPath();
          g.moveTo(box.x, y);
          g.lineTo(box.x + box.w, y);
          g.stroke();
        }
      }
      // okraje výřezu do ztracena
      const fade = (y0: number, y1: number) => {
        const [r, gg, b] = groundAt(y0 / H);
        const gr = g.createLinearGradient(0, y0, 0, y1);
        gr.addColorStop(0, `rgba(${r},${gg},${b},1)`);
        gr.addColorStop(1, `rgba(${r},${gg},${b},0)`);
        g.fillStyle = gr;
        g.fillRect(box.x, Math.min(y0, y1), box.w, Math.abs(y1 - y0));
      };
      fade(box.y, box.y + 8 * u);
      fade(box.y + box.h, box.y + box.h - 8 * u);

      const x = progress(t);
      const visible = Math.floor(x);
      // oblouky
      g.strokeStyle = C.acc;
      g.lineWidth = u * 0.55;
      stops.forEach((s, k) => {
        const from = srcPts[k];
        if (k > visible || !from) return;
        g.globalAlpha = k === visible ? 0.95 : 0.5;
        arc(g, from, pts[k], k === visible ? ease((x - k) / 0.7) : 1);
      });
      g.globalAlpha = 1;
      // místa
      for (const pl of places) {
        const p = ease((x - pl.at) / 0.3);
        if (p <= 0) continue;
        g.fillStyle = C.ink;
        g.beginPath();
        g.arc(pl.x, pl.y, u * 1.2 * p, 0, Math.PI * 2);
        g.fill();
        if (pl.label) text(g, pl.name, pl.x, pl.y - 3 * u, 2.8 * u, { a: p });
      }
      // vlnka kolem právě přidaného místa
      if (visible >= 0 && visible < stops.length) {
        const q = clamp((x - visible - 0.5) / 0.8);
        if (q > 0 && q < 1) {
          const [px, py] = pts[visible];
          g.strokeStyle = C.acc;
          g.lineWidth = u * 0.3;
          g.globalAlpha = 1 - q;
          g.beginPath();
          g.arc(px, py, u * (1.5 + 4 * q), 0, Math.PI * 2);
          g.stroke();
          g.globalAlpha = 1;
        }
      }
      g.restore();
      if (tiles.length) text(g, "© OpenStreetMap", box.x + box.w - 1.5 * u, box.y + box.h - 2 * u, 1.6 * u, { c: C.mute, al: "right", w: 400 });

      if (still) {
        intro(g, W, H, u, 1, i.title, tx().journeyOutro(Math.max(1, lastYear - firstYear)));
        const by = land ? H * 0.92 : H * 0.83;
        text(g, tx().journeyPlaces(placesCount, stops[0].src?.place ?? stops[0].place, stops[stops.length - 1].place), W / 2, by, 3.2 * u, { c: C.mute, w: 400, max: W * 0.92 });
        signatureLine(g, W, H, u, i.signature);
        return;
      }
      // letopočet a popisek
      if (t > 2.6) {
        const k = clamp(Math.floor(x), 0, stops.length - 1);
        const prev = stops[Math.max(0, k - 1)].year;
        const yr = Math.round(lerp(prev, stops[k].year, x >= 0 ? ease((x - k) / 0.35) : 0));
        text(g, String(x < 0 ? firstYear : yr), W / 2, land ? H * 0.07 : H * 0.12, 8 * u, { f: SERIF, w: 700, c: C.acc, a: (t - 2.6) / 0.4 });
        if (x >= 0) {
          const s = stops[k];
          const by = land ? H * 0.92 : H * 0.83;
          const a = clamp((x - k) / 0.3);
          text(g, caption(s), W / 2, by, 3.8 * u, { f: SERIF, w: 700, a, max: W * 0.92 });
          text(g, `${s.year} · ${s.place}`, W / 2, by + 5 * u, 3 * u, { c: C.mute, w: 400, a });
        }
      }
      intro(g, W, H, u, t, i.title, "");
      outro(
        g, W, H, u, t, D,
        tx().journeyOutro(Math.max(1, lastYear - firstYear)),
        tx().journeyPlaces(placesCount, stops[0].src?.place ?? stops[0].place, stops[stops.length - 1].place),
        i.signature,
      );
  }
}

// ── D: rodina v číslech ──

async function factsScene(i: SceneInput): Promise<Scene> {
  const [W, H] = SIZES[i.format];
  const u = Math.min(W, H) / 100;
  const f = i.data.facts;
  const T = tx().facts;
  const cards: { num: string; count: number | null; label: string; sub: string }[] = [];
  const add = (num: number | string, label: string, sub: string, count = typeof num === "number") =>
    cards.push({ num: String(num), count: count && typeof num === "number" ? num : null, label, sub });
  add(f.people, T.people(f.people), T.peopleSub);
  if (f.generations > 1) add(f.generations, T.generations(f.generations), T.generationsSub);
  if (f.earliest) add(f.earliest.value, T.earliest, f.earliest.name, false);
  if (f.male_name) add(f.male_name.name, T.maleName, T.times(f.male_name.value));
  if (f.female_name) add(f.female_name.name, T.femaleName, T.times(f.female_name.value));
  if (f.longest) add(f.longest.value, T.longest, f.longest.name);
  if (f.places > 1) add(f.places, T.places(f.places), T.placesSub);
  if (f.surnames > 1) add(f.surnames, T.surnames(f.surnames), T.surnamesSub);
  if (f.most_children) add(f.most_children.value, T.children, "");
  // nejvýš sedm karet: video má být krátké
  cards.length = Math.min(cards.length, 7);
  const per = 2.3;
  const t0 = 2.6;
  const D = t0 + cards.length * per + 3.6;
  const R = Math.min(W, H) * 0.3;
  return {
    duration: D,
    width: W,
    height: H,
    draw(g, t) {
      ground(g, W, H);
      const cx = W / 2;
      const cy = H * (W > H ? 0.47 : 0.45);
      if (t >= t0) {
        const k = Math.min(cards.length - 1, Math.floor((t - t0) / per));
        const lt = t - t0 - k * per;
        const c = cards[k];
        const a = clamp(lt / 0.35) * (k === cards.length - 1 ? 1 : clamp((per - lt) / 0.3));
        g.strokeStyle = C.line;
        g.lineWidth = u * 1.2;
        g.beginPath();
        g.arc(cx, cy, R, 0, Math.PI * 2);
        g.stroke();
        g.strokeStyle = C.acc;
        g.beginPath();
        g.arc(cx, cy, R, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * ease(lt / 1.4));
        g.stroke();
        const shown = c.count !== null ? String(Math.round(c.count * ease(lt / 1.1))) : c.num;
        const size = shown.length > 6 ? 9 : shown.length > 3 ? 13 : 17;
        text(g, shown, cx, cy - 2 * u, size * u, { f: SERIF, w: 700, a, max: R * 1.7 });
        wrap(g, c.label, 3.6 * u, 600, SANS, R * 1.5).forEach((l, n) =>
          text(g, l, cx, cy + R * 0.5 + n * 4.4 * u, 3.6 * u, { a }),
        );
        text(g, c.sub, cx, cy + R + 8 * u, 3.4 * u, { a, c: C.mute, w: 400, max: W * 0.9 });
        for (let j = 0; j < cards.length; j++) {
          g.fillStyle = j <= k ? C.ink : C.line;
          const bw = (W * 0.8) / cards.length;
          g.fillRect(W * 0.1 + j * bw + 2, H * 0.04, bw - 4, u * 0.6);
        }
      }
      intro(g, W, H, u, t, i.title, "");
      outro(g, W, H, u, t, D, i.title, T.outro(f.people, f.generations), i.signature);
    },
    still(g) {
      // všechny karty naráz v mřížce
      ground(g, W, H);
      const lines = wrap(g, i.title, 6.4 * u, 700, SERIF, W * 0.86);
      lines.forEach((l, n) => text(g, l, W / 2, H * 0.08 + n * 7.4 * u, 6.4 * u, { f: SERIF, w: 700 }));
      const top = H * 0.08 + lines.length * 7.4 * u + 2 * u;
      const bottom = H - 9 * u;
      const cols = W > H ? 4 : cards.length > 4 || W === H ? 2 : 1;
      const rowsN = Math.ceil(cards.length / cols);
      const cw = (W * 0.9) / cols;
      const ch = (bottom - top) / rowsN;
      cards.forEach((c, k) => {
        const col = k % cols;
        const row = Math.floor(k / cols);
        // poslední řada se zarovná na střed
        const inRow = row === rowsN - 1 ? cards.length - row * cols : cols;
        const x = W / 2 + (col - (inRow - 1) / 2) * cw;
        const y = top + (row + 0.5) * ch;
        const size = Math.min(ch * 0.42, cw * 0.32) / (c.num.length > 6 ? 1.9 : c.num.length > 3 ? 1.35 : 1);
        g.fillStyle = "rgba(143,196,171,0.08)";
        g.strokeStyle = C.line;
        g.lineWidth = u * 0.25;
        g.beginPath();
        g.roundRect(x - cw / 2 + u, y - ch / 2 + u, cw - 2 * u, ch - 2 * u, 2 * u);
        g.fill();
        g.stroke();
        text(g, c.num, x, y - ch * 0.12, size, { f: SERIF, w: 700, c: C.acc, max: cw * 0.85 });
        const ls = Math.min(3.4 * u, ch * 0.11);
        text(g, c.label, x, y + ch * 0.17, ls, { max: cw * 0.88 });
        text(g, c.sub, x, y + ch * 0.17 + ls * 1.25, ls * 0.85, { c: C.mute, w: 400, max: cw * 0.88 });
      });
      signatureLine(g, W, H, u, i.signature);
    },
  };
}

// ── E: výročí ──

export interface Anniversary {
  kind: "birth" | "death";
  /** Kolik let uplyne letos. */
  years: number;
  year: number;
  detail: string;
}

/** Jak „kulaté“ je výročí (víc = kulatější). */
const roundness = (n: number) => (n % 100 === 0 ? 4 : n % 50 === 0 ? 3 : n % 25 === 0 ? 2 : n % 10 === 0 ? 1 : 0);

/** Letošní výročí narození nebo úmrtí osoby; přednost má kulatější, pak narození. */
export function anniversary(d: VideoData, thisYear = new Date().getFullYear()): Anniversary | null {
  if (d.person.hidden) return null;
  const options: Anniversary[] = [];
  const add = (kind: "birth" | "death", year: number | null) => {
    if (year === null || thisYear - year <= 0) return;
    const item = d.life.find((it) => it.kind === kind || (kind === "birth" && it.kind === "baptism") || (kind === "death" && it.kind === "burial"));
    options.push({ kind, years: thisYear - year, year, detail: item?.detail ?? "" });
  };
  add("birth", d.person.birth);
  add("death", d.person.death);
  if (!options.length) return null;
  return options.reduce((best, o) => (roundness(o.years) > roundness(best.years) ? o : best));
}

async function anniversaryScene(i: SceneInput): Promise<Scene> {
  const [W, H] = SIZES[i.format];
  const u = Math.min(W, H) / 100;
  const d = i.data;
  const a = anniversary(d)!;
  const land = W > H;
  const portrait = d.person.portrait ? await loadImage(mediaUrl(d.person.portrait)) : null;
  const D = 7;
  const years = d.person.birth !== null ? `${d.person.birth}${d.person.death !== null ? `–${d.person.death}` : ""}` : "";
  const r = u * (land ? 16 : 19);
  const cx = land ? W * 0.3 : W / 2;
  const cy = land ? H * 0.5 : H * 0.42;
  const tx0 = land ? W * 0.66 : W / 2;
  const tw = land ? W * 0.56 : W * 0.86;

  const paint = (g: G, t: number, still: boolean) => {
    ground(g, W, H);
    const k = (from: number) => (still ? 1 : ease((t - from) / 0.7));
    // velké číslo za portrétem
    text(g, String(a.years), cx, cy, r * 2.2, { f: SERIF, w: 700, c: C.acc, a: 0.12 * k(0.2) });
    silhouette(g, cx, cy, r * (0.85 + 0.15 * k(0.6)), portrait, d.person, sexColor(d.person));
    // nadpis
    const head = wrap(g, i.title, 6 * u, 700, SERIF, tw, 3);
    const hy = land ? H * 0.32 : H * 0.1;
    head.forEach((l, n) => text(g, l, tx0, hy + n * 7 * u, 6 * u, { f: SERIF, w: 700, a: k(0) }));
    const ny = land ? hy + head.length * 7 * u + 5 * u : cy + r + 9 * u;
    text(g, d.person.name, tx0, ny, 5.6 * u, { f: SERIF, w: 700, c: C.acc, a: k(1.4), max: tw });
    if (years) text(g, years, tx0, ny + 6.5 * u, 3.6 * u, { c: C.ink, w: 400, a: k(2), max: tw });
    if (a.detail) text(g, a.detail, tx0, ny + 12 * u, 3.2 * u, { c: C.mute, w: 400, a: k(2.4), max: tw });
    if (still) signatureLine(g, W, H, u, i.signature);
    else if (i.signature) text(g, tx().madeWith, W / 2, H - 4 * u, 2.4 * u, { c: C.mute, w: 400, a: k(4) });
  };
  return { duration: D, width: W, height: H, draw: (g, t) => paint(g, t, false), still: (g) => paint(g, D, true) };
}

/** Připraví scénu (načte portréty, fotky a dlaždice mapy). */
export function prepare(i: SceneInput): Promise<Scene> {
  switch (i.concept) {
    case "tree":
      return i.descendants ? descendantsScene(i) : treeScene(i);
    case "life":
      return lifeScene(i);
    case "journey":
      return journeyScene(i);
    case "anniversary":
      return anniversaryScene(i);
    default:
      return factsScene(i);
  }
}
