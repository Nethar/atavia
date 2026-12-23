// Rozvržení hlavního okna (šířka a skrytí seznamu osob), pamatuje se mezi spuštěními.

const KEY = "layout";
export const LIST_WIDTH = 352; // 22rem

export interface Layout {
  listWidth: number;
  /** Seznam osob je skrytý, místo něj je vlevo úzký proužek. */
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
