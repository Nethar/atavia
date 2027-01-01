// Rozměry tisku stromu v milimetrech pro náhled a popisky okna Tisk a export.
// Počítá stejně jako jádro (svg_to_pdf v render.rs), takže náhled odpovídá hotovému PDF.

export type Paper = "A4" | "A3" | "A5" | "Letter";
export type PaperOrientation = "auto" | "portrait" | "landscape";
export type PrintMode = "fit" | "tiled" | "poster";

const PAPER_MM: Record<Paper, [number, number]> = {
  A4: [210, 297],
  A3: [297, 420],
  A5: [148, 210],
  Letter: [215.9, 279.4],
};
const PT_PER_MM = 72 / 25.4;
/** Bod obrazovky (96 na palec) v milimetrech při 100 %. */
const MM_PER_PX = 25.4 / 96;
/** Místo na číslo stránky pod stromem na více stránkách. */
const FOOTER = 14 / PT_PER_MM;
/** PDF dovoluje stranu nejvýš 14 400 bodů. */
const MAX_SIDE = 14_400 / PT_PER_MM;

export interface PrintOptions {
  mode: PrintMode;
  paper: Paper;
  orientation: PaperOrientation;
  margin: number;
  /** Velikost stromu (1 = jako na obrazovce); na jednu stránku se nepoužije. */
  scale: number;
}

export interface PrintGeometry {
  /** Celá plocha: papír, plakát nebo listy slepené k sobě (vnější okraje zůstanou). */
  width: number;
  height: number;
  /** Strom na ploše. */
  content: { x: number; y: number; w: number; h: number };
  margin: number;
  cols: number;
  rows: number;
  /** Jeden list i s okraji (u plakátu celý plakát). */
  sheet: { w: number; h: number };
  /** Plocha stromu na jednom listu. */
  cell: { w: number; h: number };
  landscape: boolean;
  /** Skutečné zvětšení stromu na papíru (1 = jako na obrazovce). */
  scale: number;
}

/** `width` × `height` je obsah v bodech obrazovky i s okrajem a nadpisem (rozměr SVG). */
export function printGeometry(width: number, height: number, o: PrintOptions): PrintGeometry {
  const [short, long] = PAPER_MM[o.paper];
  const margin = Math.min(Math.max(0, o.margin), short * 0.4);
  const [w, h] = [width * MM_PER_PX, height * MM_PER_PX];
  const landscape = o.orientation === "auto" ? w > h : o.orientation === "landscape";
  const [pw, ph] = landscape ? [long, short] : [short, long];

  if (o.mode === "poster") {
    const size = [w * o.scale + 2 * margin, h * o.scale + 2 * margin];
    const fit = Math.min(1, MAX_SIDE / Math.max(...size));
    const content = { x: margin * fit, y: margin * fit, w: w * o.scale * fit, h: h * o.scale * fit };
    return {
      width: size[0] * fit, height: size[1] * fit, content, margin: margin * fit,
      cols: 1, rows: 1, sheet: { w: size[0] * fit, h: size[1] * fit }, cell: { w: content.w, h: content.h }, landscape: w > h, scale: o.scale * fit,
    };
  }

  if (o.mode === "fit") {
    const cell = { w: pw - 2 * margin, h: ph - 2 * margin };
    const scale = Math.min(cell.w / w, cell.h / h);
    const content = { x: (pw - w * scale) / 2, y: (ph - h * scale) / 2, w: w * scale, h: h * scale };
    return { width: pw, height: ph, content, margin, cols: 1, rows: 1, sheet: { w: pw, h: ph }, cell, landscape, scale };
  }

  const cell = { w: pw - 2 * margin, h: ph - 2 * margin - FOOTER };
  // drobná tolerance (půl bodu) jako v jádru, aby zaokrouhlení nepřidalo prázdnou stránku
  const count = (size: number, area: number) => Math.max(1, Math.ceil((size - 0.5 / PT_PER_MM) / area));
  const [cw, ch] = [w * o.scale, h * o.scale];
  const [cols, rows] = [count(cw, cell.w), count(ch, cell.h)];
  const width_ = cols * cell.w + 2 * margin;
  // pod poslední řadou zůstane i místo na číslo stránky
  const height_ = rows * cell.h + 2 * margin + FOOTER;
  return {
    width: width_, height: height_, margin, cols, rows, sheet: { w: pw, h: ph }, cell, landscape, scale: o.scale,
    content: { x: (width_ - cw) / 2, y: margin + (rows * cell.h - ch) / 2, w: cw, h: ch },
  };
}

/** Výška písma na papíru v bodech (pt); `px` je velikost na obrazovce. */
export const textPt = (px: number, scale: number) => px * 0.75 * scale;

/** Největší náhled na obrazovce (body); větší obrázek by prohlížeč jen zmenšoval a písmo by se rozpadlo. */
const PREVIEW = { w: 860, h: 560 };

/** Zvětšení obrázku stromu pro náhled na displeji s `density` body na bod obrazovky. */
export function previewScale(width: number, height: number, density: number): number {
  return Math.min(4, Math.min(PREVIEW.w / width, PREVIEW.h / height) * Math.min(3, Math.max(1.25, density)));
}
