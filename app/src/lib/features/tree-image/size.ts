// Velikost obrázku stromu do schránky. Schránka a programy, do kterých se vkládá, drží obrázek
// i nekomprimovaný (šířka × výška × 4 bajty), proto je omezený celkový počet bodů, ne jen strana.

/** Nejvíc bodů obrázku: nekomprimovaný má 64 MB, uložený jako PNG většinou jen jednotky MB. */
export const MAX_PIXELS = 16_000_000;
/** Nejdelší strana; delší obrázek část programů a grafických karet nezobrazí. */
export const MAX_SIDE = 16_384;
/** Zvětšení proti obrazovce při 100 %, když se obrázek vejde do omezení. */
const SCALE = 3;
/** Výška písma v bodech obrázku, při které je dobře čitelné, a pod kterou se už nedá přečíst. */
const GOOD_TEXT = 14;
const MIN_TEXT = 6;

/** Měřítko obrázku pro obsah `width` × `height` s nejmenším písmem `text` (v bodech obrazovky). */
export function imageScale(width: number, height: number, text: number): { scale: number; readable: boolean } {
  // vějíř s mnoha generacemi má písmo hodně drobné, potřebuje větší zvětšení než strom
  const wanted = Math.max(SCALE, GOOD_TEXT / text);
  const scale = Math.min(wanted, Math.sqrt(MAX_PIXELS / (width * height)), MAX_SIDE / Math.max(width, height));
  return { scale, readable: text * scale >= MIN_TEXT };
}

/** Výřez v souřadnicích rozvržení stromu nebo vějíře. */
export interface Crop {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Rozměry a viewBox výsledného SVG: celý obsah `w` × `h`, nebo výřez posunutý o `dx`, `dy`. */
export function svgFrame(w: number, h: number, crop: Crop | undefined, dx: number, dy: number): string {
  if (!crop) return `width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"`;
  const [cw, ch] = [Math.ceil(crop.w), Math.ceil(crop.h)];
  return `width="${cw}" height="${ch}" viewBox="${crop.x + dx} ${crop.y + dy} ${cw} ${ch}"`;
}
