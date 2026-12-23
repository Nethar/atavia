// Údaje u události (kmotr, oddávající, svědek …) mají pevné pořadí bez ohledu na to, kdy je
// uživatel přidal. Stejné pořadí má jádro (`DETAIL_ORDER` v card.rs).
export const DETAIL_ORDER = ["midwife", "godparent", "cause", "last_rites", "officiant", "witness", "witnesses"];

const rank = (kind: string) => {
  const i = DETAIL_ORDER.indexOf(kind);
  return i < 0 ? DETAIL_ORDER.length : i;
};

/** Kam nový údaj patří: za poslední téhož druhu, jinak za druhy, které jsou před ním. */
export function detailPlace(details: { kind: string }[], kind: string): number {
  return details.reduce((at, d, i) => (rank(d.kind) <= rank(kind) ? i + 1 : at), 0);
}
