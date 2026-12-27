// Posun plochy kolečkem myši (strom, vějíř, Moje stromy, časová osa).

/**
 * O kolik posunout pohled. Se Shiftem jde svislé kolečko do stran (nahoru = doleva).
 * Kde to udělá už systém a pošle vodorovný posun sám, použije se beze změny.
 */
export function wheelPan(e: Pick<WheelEvent, "deltaX" | "deltaY" | "shiftKey">): { dx: number; dy: number } {
  if (e.shiftKey && e.deltaX === 0) return { dx: e.deltaY, dy: 0 };
  return { dx: e.deltaX, dy: e.deltaY };
}
