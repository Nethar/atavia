// Přepočet pohledu na strom, když se změní velikost plochy.
import type { Bounds, View } from "$lib/tree/camera";

export type Size = { width: number; height: number };

/** Totéž místo stromu uprostřed plochy, přiblížení se nemění. */
export const sameCentre = (v: View, from: Size, to: Size): View => ({
  scale: v.scale,
  tx: v.tx + (to.width - from.width) / 2,
  ty: v.ty + (to.height - from.height) / 2,
});

/** Celý strom je na ploše vidět (na bod přesně). */
export const insideView = (v: View, b: Bounds, size: Size): boolean =>
  v.tx + b.minX * v.scale >= -1 &&
  v.ty + b.minY * v.scale >= -1 &&
  v.tx + (b.minX + b.width) * v.scale <= size.width + 1 &&
  v.ty + (b.minY + b.height) * v.scale <= size.height + 1;
