// Pohled na plochu stromu: plynulý přesun a oddálení, které ukáže přidané osoby.

export type View = { tx: number; ty: number; scale: number };
export type Rect = { x: number; y: number; w: number; h: number };

/** Probíhající přesun pohledu. */
export interface Flight {
  /** Zastaví přesun tam, kde zrovna je. */
  stop(): void;
  /** Přesun ještě běží. */
  active(): boolean;
  /** Strom se během přesunu posunul (v souřadnicích plochy); pohled se posune s ním. */
  shift(dx: number, dy: number): void;
}

const MS = 350;

/** Plynule přesune pohled. Mění jen pohled, strom už je hotový, takže se dá kdykoli zastavit. */
export function fly(from: View, to: View, set: (v: View) => void): Flight {
  const reduce = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reduce || typeof requestAnimationFrame === "undefined") {
    set(to);
    return { stop() {}, active: () => false, shift() {} };
  }
  let a = from;
  let b = to;
  let done = false;
  const start = performance.now();
  const step = (now: number) => {
    if (done) return;
    const k = Math.min(1, Math.max(0, (now - start) / MS));
    const e = 1 - Math.pow(1 - k, 3);
    const mix = (x: number, y: number) => x + (y - x) * e;
    set({ tx: mix(a.tx, b.tx), ty: mix(a.ty, b.ty), scale: mix(a.scale, b.scale) });
    if (k < 1) requestAnimationFrame(step);
    else done = true;
  };
  requestAnimationFrame(step);
  const moved = (v: View, dx: number, dy: number): View => ({ ...v, tx: v.tx - dx * v.scale, ty: v.ty - dy * v.scale });
  return {
    stop() {
      done = true;
    },
    active: () => !done,
    shift(dx, dy) {
      a = moved(a, dx, dy);
      b = moved(b, dx, dy);
    },
  };
}

/**
 * Okraj kolem ukázaných osob a nejmenší přiblížení, při kterém jdou boxy ještě číst. Aby se vešly
 * všechny generace nad sebou (nebo vedle sebe), smí se pohled oddálit ještě víc, až na `SMALLEST`.
 */
const PAD = 48;
export const READABLE = 0.35;
const SMALLEST = 0.2;

/**
 * Pohled, ve kterém jsou vidět `added` (přidané osoby) i osoba `keep`. Osoba zůstane na svém
 * místě, dokud to jde; pohled se jen oddálí (nejvýš z `base`, nejméně na čitelnou velikost)
 * a posune o tolik, kolik je potřeba. Co se nevejde ani tak, zůstane za okrajem.
 * `horizontal` je strom na šířku (generace vedle sebe).
 */
export function revealView(view: View, base: number, added: Rect, keep: Rect, width: number, height: number, horizontal = false): View {
  const x1 = Math.min(added.x, keep.x);
  const y1 = Math.min(added.y, keep.y);
  const x2 = Math.max(added.x + added.w, keep.x + keep.w);
  const y2 = Math.max(added.y + added.h, keep.y + keep.h);
  const fitX = (width - 2 * PAD) / (x2 - x1);
  const fitY = (height - 2 * PAD) / (y2 - y1);
  const generations = Math.max(SMALLEST, horizontal ? fitX : fitY);
  const scale = Math.min(base, Math.max(Math.min(fitX, fitY), Math.min(READABLE, generations)));
  const axis = (t: number, lo: number, hi: number, kLo: number, kHi: number, size: number) => {
    const middle = (kLo + kHi) / 2;
    // osoba na stejném místě obrazovky
    let next = t + middle * view.scale - middle * scale;
    const fits = (hi - lo) * scale <= size - 2 * PAD + 0.5;
    const [a, b] = fits ? [lo, hi] : [kLo, kHi];
    next = Math.min(next, size - PAD - b * scale);
    return Math.max(next, PAD - a * scale);
  };
  return {
    scale,
    tx: axis(view.tx, x1, x2, keep.x, keep.x + keep.w, width),
    ty: axis(view.ty, y1, y2, keep.y, keep.y + keep.h, height),
  };
}

/** Obsah stromu v jeho souřadnicích a místo u okrajů plochy, které zabírají tlačítka a legenda (px). */
export type Bounds = { minX: number; minY: number; width: number; height: number };
export type Insets = { left: number; right: number; top: number; bottom: number };

/** Celý strom do okna: největší přiblížení (nejvýš `max`), při kterém se vejde i s okrajem `pad`. */
export function wholeView(b: Bounds, width: number, height: number, room: Insets, pad: number, max: number): View {
  const w = width - room.left - room.right;
  const h = height - room.top - room.bottom;
  const scale = Math.min(max, Math.max(0.05, Math.min(w / (b.width + 2 * pad), h / (b.height + 2 * pad))));
  return {
    scale,
    tx: room.left + w / 2 - (b.minX + b.width / 2) * scale,
    ty: room.top + h / 2 - (b.minY + b.height / 2) * scale,
  };
}

/** Běžná velikost: tlačítko „Na osobu“ a největší přiblížení po otevření (malý strom nenaskočí obří). */
export const NORMAL = 0.9;
/** Pod tímhle přiblížením už celý strom po otevření nic neřekne. */
const OVERVIEW = 0.3;
/** Největší přiblížení po otevření stromu, který se celý čitelně nevejde. */
const PART = 0.5;

/**
 * Pohled po otevření stromu: celý strom, dokud je čitelný. Z většího je vidět část kolem hlavní osoby
 * `root`: osoba je co nejblíž středu, ale za okrajem stromu nezůstane prázdné místo. U předků a potomků
 * je proto osoba u kraje a plochu zaplní příbuzní, uprostřed stromu zůstane uprostřed. Přiblížení je
 * takové, aby se strom vešel aspoň na výšku, nebo na šířku, pokud to čitelně jde.
 */
export function openingView(b: Bounds, root: Rect, width: number, height: number, room: Insets, pad: number): View {
  const whole = wholeView(b, width, height, room, pad, NORMAL);
  if (whole.scale >= OVERVIEW) return whole;
  const fitX = (width - room.left - room.right) / (b.width + 2 * pad);
  const fitY = (height - room.top - room.bottom) / (b.height + 2 * pad);
  const scale = Math.min(PART, Math.max(OVERVIEW, fitX, fitY));
  const axis = (min: number, size: number, middle: number, from: number, to: number) => {
    const lo = to - (min + size + pad) * scale;
    const hi = from - (min - pad) * scale;
    // v tomhle směru se strom vejde celý
    if (lo >= hi) return (lo + hi) / 2;
    return Math.min(hi, Math.max(lo, (from + to) / 2 - middle * scale));
  };
  return {
    scale,
    tx: axis(b.minX, b.width, root.x + root.w / 2, room.left, width - room.right),
    ty: axis(b.minY, b.height, root.y + root.h / 2, room.top, height - room.bottom),
  };
}
