// Kam míří výřez portrétu: umístění obrázku, který celý vyplní rámeček (kruh ve stromu,
// portrét na kartě) tak, aby byl střed obličeje co nejblíž středu rámečku.

export interface Focus {
  /** Střed výřezu jako zlomek šířky a výšky obrázku (0–1). */
  x: number;
  y: number;
  /** Šířka obrázku ku výšce. */
  ratio: number;
}

interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Posun obrázku o velikosti `size` v okénku `view`, aby byl `center` uprostřed a okénko zůstalo plné. */
const shift = (size: number, view: number, center: number) => Math.min(Math.max(size * center - view / 2, 0), size - view);

/** Celý obrázek kolem rámečku (rámeček ho ořízne). Bez známého středu zůstane rámeček. */
export function imageRect(box: Box, f: Focus | undefined): Box {
  if (!f) return box;
  const w = Math.max(box.w, box.h * f.ratio);
  const h = Math.max(box.h, box.w / f.ratio);
  return { x: box.x - shift(w, box.w, f.x), y: box.y - shift(h, box.h, f.y), w, h };
}

/**
 * Totéž jako styl pro `<img>` v rámečku o poměru stran `frame`, který má `position: relative`
 * a `overflow: hidden`. Místo `object-position` se posouvá celý obrázek: WebKit po pouhé
 * změně `object-position` obrázek nepřekreslí.
 */
export function imageStyle(frame: number, f: Focus | undefined): string {
  const r = imageRect({ x: 0, y: 0, w: frame, h: 1 }, f);
  const pc = (v: number) => `${Math.round(v * 1e4) / 100}%`;
  return `position:absolute;left:${pc(r.x / frame)};top:${pc(r.y)};width:${pc(r.w / frame)};height:${pc(r.h)};object-fit:cover;object-position:50% 0`;
}

/** Střed hlavy z největšího nalezeného obličeje; o kousek výš, protože rámeček obličeje nezahrnuje vlasy. */
export function headCenter(rects: Box[]): [number, number] | null {
  const f = rects.reduce<Box | null>((best, r) => (!best || r.w * r.h > best.w * best.h ? r : best), null);
  return f && [f.x + f.w / 2, f.y + f.h * 0.42];
}
