// Pohled na výseč vějíře nalezenou hledáním.
import type { View } from "$lib/tree/camera";
import type { FanSegment } from "./fanLayout";

/** Velikost písma na obrazovce, při které se jméno dobře čte, a největší, která ještě není zbytečně velká. */
const READ = 14;
const LARGE = 40;
/** Největší přiblížení vějíře. */
export const MAX_SCALE = 40;

/**
 * Pohled se jménem ve výseči uprostřed plochy (`width` × `height`). Přiblížení `scale` se změní,
 * jen když by jméno bylo nečitelně malé (vnější generace) nebo zbytečně velké.
 */
export function segmentView(scale: number, s: Pick<FanSegment, "x" | "y" | "lines">, width: number, height: number): View {
  const size = Math.max(0, ...s.lines.map((l) => l.size)) || READ;
  const next = Math.min(MAX_SCALE, Math.max(READ / size, Math.min(scale, LARGE / size)));
  return { scale: next, tx: width / 2 - s.x * next, ty: height / 2 - s.y * next };
}
