// Výřez portrétu: rámeček v poměru stran portrétu na kartě (4 : 5), v bodech obrázku.
import type { FaceRect } from "../faces/api";

/** Rámeček výřezu; výška je vždy `w / RATIO`. */
export interface Crop {
  x: number;
  y: number;
  w: number;
}

/** Šířka ku výšce, stejně jako portrét na kartě osoby. */
export const RATIO = 4 / 5;
/** Největší šířka uloženého výřezu v bodech (výška 1200). */
const MAX_WIDTH = 960;

export const heightOf = (c: Crop) => c.w / RATIO;

const clamp = (v: number, min: number, max: number) => Math.min(Math.max(v, min), Math.max(min, max));

/** Největší šířka rámečku, který se do obrázku vejde. */
export const maxWidth = (width: number, height: number) => Math.min(width, height * RATIO);

/** Nejmenší šířka rámečku: aby šel chytit a výřez nebyl jen pár bodů. */
export const minWidth = (width: number, height: number) =>
  Math.min(maxWidth(width, height), Math.max(24, maxWidth(width, height) * 0.05));

/** Rámeček upravený tak, aby se vešel do obrázku. */
export function fit(c: Crop, width: number, height: number): Crop {
  const w = clamp(c.w, minWidth(width, height), maxWidth(width, height));
  return { x: clamp(c.x, 0, width - w), y: clamp(c.y, 0, height - w / RATIO), w };
}

/** Rámeček se středem v bodě. */
export function around(cx: number, cy: number, w: number, width: number, height: number): Crop {
  const size = clamp(w, minWidth(width, height), maxWidth(width, height));
  return fit({ x: cx - size / 2, y: cy - size / RATIO / 2, w: size }, width, height);
}

/** Největší rámeček uprostřed (stejný výsek, jaký ukazuje karta u celé fotky). */
export const whole = (width: number, height: number) => around(width / 2, height / 2, Infinity, width, height);

/** Rámeček kolem obličeje i s vlasy a krkem. */
export function aroundFace(f: FaceRect, width: number, height: number): Crop {
  const w = Math.max(f.w * width, f.h * height * RATIO) * 1.7;
  return around((f.x + f.w / 2) * width, (f.y + f.h / 2) * height, w, width, height);
}

/** Zvětší nebo zmenší rámeček kolem jeho středu. */
export function scaled(c: Crop, factor: number, width: number, height: number): Crop {
  return around(c.x + c.w / 2, c.y + heightOf(c) / 2, c.w * factor, width, height);
}

/** Rámeček tažený z pevného rohu `ax, ay` k bodu `px, py`; z obrázku nevyjede. */
export function dragged(ax: number, ay: number, px: number, py: number, width: number, height: number): Crop {
  const right = px >= ax;
  const down = py >= ay;
  const room = Math.min(right ? width - ax : ax, (down ? height - ay : ay) * RATIO);
  const w = clamp(Math.max(Math.abs(px - ax), Math.abs(py - ay) * RATIO), Math.min(minWidth(width, height), room), room);
  return { x: right ? ax : ax - w, y: down ? ay : ay - w / RATIO, w };
}

/** Vyřízne část obrázku a vrátí ji jako JPG v base64. */
export function render(img: HTMLImageElement, c: Crop): string {
  const width = Math.max(1, Math.round(Math.min(c.w, MAX_WIDTH)));
  const height = Math.max(1, Math.round(width / RATIO));
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const g = canvas.getContext("2d")!;
  // průhledná místa by v JPG zčernala
  g.fillStyle = "#fff";
  g.fillRect(0, 0, width, height);
  g.imageSmoothingQuality = "high";
  g.drawImage(img, c.x, c.y, c.w, heightOf(c), 0, 0, width, height);
  return canvas.toDataURL("image/jpeg", 0.92).split(",")[1];
}
