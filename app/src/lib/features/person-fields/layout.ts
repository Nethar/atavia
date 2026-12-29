// Rozvržení hlavního okna (šířka a skrytí seznamu osob), pamatuje se mezi spuštěními.

const KEY = "layout";
export const LIST_WIDTH = 352; // 22rem
/** Kolik místa potřebuje karta na dva sloupce (52rem, viz PersonCardView, a okraje kolem ní). */
const TWO_COLUMNS = 905;
const NARROWEST = 280;

/**
 * Šířka seznamu v ploše vedle levého pruhu. Kdo si ji nastavil sám, má svou; výchozí se zúží,
 * když to stačí, aby karta zůstala ve dvou sloupcích.
 */
export function listWidthFor(width: number, area: number): number {
  const free = area - TWO_COLUMNS;
  return width === LIST_WIDTH && free >= NARROWEST && free < width ? free : width;
}

export interface Layout {
  listWidth: number;
  /** Seznam osob je skrytý (tlačítko Seznam v levém pruhu). */
  listHidden: boolean;
}

export function loadLayout(): Layout {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Layout>;
    const w = Number(saved.listWidth);
    return { listWidth: w >= 150 && w <= 2000 ? w : LIST_WIDTH, listHidden: saved.listHidden === true };
  } catch {
    return { listWidth: LIST_WIDTH, listHidden: false };
  }
}

export function saveLayout(layout: Layout) {
  localStorage.setItem(KEY, JSON.stringify(layout));
}
