// Strom na celé ploše okna: zmizí lišty, seznam osob i nastavení a zůstane jen plocha stromu
// (automatického, ručně upraveného i vějíře). Mezi spuštěními se nepamatuje.
import type { Bounds, View } from "$lib/tree/camera";
import { insideView, sameCentre, type Size } from "./resize";

const state = $state({ on: false });

export const fullTree = {
  get on() {
    return state.on;
  },
  open: () => void (state.on = true),
  close: () => void (state.on = false),
};

/** Esc má nejdřív práci uvnitř plochy: otevřené okno, hledání, výběr. Prvky se hlásí atributem. */
export const escapeTaken = () => !!document.querySelector("[aria-modal], [data-escape-first]");

/**
 * Pohled po zvětšení plochy na celé okno a zpět: byl-li vidět celý strom, je vidět celý i potom,
 * jinak zůstane uprostřed totéž místo ve stejném přiblížení. Nezměnil-li se pohled mezitím, vrátí se
 * po zmenšení přesně ten původní. Skrytý strom (otevřená je karta)
 * se srovná, až bude zase vidět. Volá se při vzniku komponenty.
 */
export function keepViewInFull(o: {
  plane: () => Element | null;
  bounds: () => Bounds | null | undefined;
  view: () => View;
  set: (v: View) => void;
  /** Celý strom do okna. */
  fit: () => void;
}) {
  $effect(() => {
    const plane = o.plane();
    if (!plane) return;
    let last: Size | null = null;
    let was = false;
    /** Pohled před zvětšením a hned po něm. */
    let entry: { size: Size; before: View; shown: View } | null = null;
    const watch = new ResizeObserver(() => {
      const r = plane.getBoundingClientRect();
      if (!r.width || !r.height) return;
      const now = { width: r.width, height: r.height };
      const full = fullTree.on;
      const bounds = o.bounds();
      if (last && bounds && full !== was) {
        const before = o.view();
        const same = entry && before.tx === entry.shown.tx && before.ty === entry.shown.ty && before.scale === entry.shown.scale;
        if (!full && entry && same) o.set(sameCentre(entry.before, entry.size, now));
        else follow(before, bounds, last, now, full);
        entry = full ? { size: last, before, shown: o.view() } : null;
      }
      last = now;
      was = full;
    });
    const follow = (before: View, bounds: Bounds, last: Size, now: Size, full: boolean) => {
      const centred = sameCentre(before, last, now);
      const whole = insideView(before, bounds, last);
      if (whole) o.fit();
      // malý strom se na větší ploše nezmenší a při návratu nezvětší, jen zůstane uprostřed
      const useful = whole && (full ? o.view().scale > before.scale : o.view().scale < before.scale);
      if (!useful) o.set(centred);
    };
    watch.observe(plane);
    return () => watch.disconnect();
  });
}
