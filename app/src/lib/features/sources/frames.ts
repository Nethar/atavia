// Červený rámeček na fotce zápisu: převody a výřez pro náhled. Míry jsou v miliontinách
// šířky a výšky fotky (tak, jak je vidět, po otočení podle EXIF).
import type { ImageFrame } from "../../types";

export const UNIT = 1_000_000;
/** Nejmenší rámeček (1 % rozměru), aby šel ještě chytit. */
export const MIN = 10_000;

export type Rect = Omit<ImageFrame, "media">;
/** Které okraje se táhnou (l/r, t/b; roh má oba), nebo celý rámeček. */
export type Grip = "l" | "r" | "t" | "b" | "lt" | "rt" | "lb" | "rb" | "move";

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, Math.round(v)));

/** Rámeček mezi dvěma body (v podílech 0–1 fotky). */
export function between(a: { x: number; y: number }, b: { x: number; y: number }): Rect {
  const x = [a.x, b.x].map((v) => clamp(v * UNIT, 0, UNIT)).sort((p, q) => p - q);
  const y = [a.y, b.y].map((v) => clamp(v * UNIT, 0, UNIT)).sort((p, q) => p - q);
  const width = Math.max(MIN, x[1] - x[0]);
  const height = Math.max(MIN, y[1] - y[0]);
  return { left: Math.min(x[0], UNIT - width), top: Math.min(y[0], UNIT - height), width, height };
}

/** Posun rohu, okraje nebo celého rámečku o dx, dy (v podílech fotky). */
export function drag(r: Rect, grip: Grip, dx: number, dy: number): Rect {
  const x = dx * UNIT;
  const y = dy * UNIT;
  if (grip === "move")
    return { ...r, left: clamp(r.left + x, 0, UNIT - r.width), top: clamp(r.top + y, 0, UNIT - r.height) };
  const right = r.left + r.width;
  const bottom = r.top + r.height;
  const l = grip.includes("l") ? clamp(r.left + x, 0, right - MIN) : r.left;
  const t = grip.includes("t") ? clamp(r.top + y, 0, bottom - MIN) : r.top;
  const rr = grip.includes("r") ? clamp(right + x, r.left + MIN, UNIT) : right;
  const bb = grip.includes("b") ? clamp(bottom + y, r.top + MIN, UNIT) : bottom;
  return { left: l, top: t, width: rr - l, height: bb - t };
}

/** Rámeček vložený klávesnicí: pruh uprostřed, který se upraví šipkami (viz `byKey`). */
export const START: Rect = { left: 50_000, top: 350_000, width: 900_000, height: 250_000 };

const ARROWS: Record<string, [number, number]> = { ArrowLeft: [-0.01, 0], ArrowRight: [0.01, 0], ArrowUp: [0, -0.01], ArrowDown: [0, 0.01] };
/** Rámeček po stisku šipky: posune se, se Shiftem se změní velikost; jiná klávesa vrátí null. */
export function byKey(r: Rect, key: string, shift: boolean): Rect | null {
  const d = ARROWS[key];
  return d ? drag(r, shift ? "rb" : "move", d[0], d[1]) : null;
}

/** Velikost a posun celé fotky v okénku `box`, aby okénko vyplnila označená část (bez
 *  rámečku celá fotka). Široký zápis ukazuje začátek, svisle je na střed. */
export function cover(natural: { w: number; h: number }, box: { w: number; h: number }, frame: Rect | null) {
  const f = frame ?? { left: 0, top: 0, width: UNIT, height: UNIT };
  const w = (f.width / UNIT) * natural.w;
  const h = (f.height / UNIT) * natural.h;
  const scale = Math.max(box.w / w, box.h / h);
  return {
    width: natural.w * scale,
    height: natural.h * scale,
    left: -(f.left / UNIT) * natural.w * scale + (frame ? 0 : (box.w - w * scale) / 2),
    top: -(f.top / UNIT) * natural.h * scale + (box.h - h * scale) / 2,
  };
}

export function frameOf(frames: ImageFrame[] | undefined, media: number): ImageFrame | null {
  return frames?.find((f) => f.media === media) ?? null;
}
