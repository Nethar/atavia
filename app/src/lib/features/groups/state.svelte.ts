// Filtr seznamu osob (skupina, nepřipojené nebo naposledy upravené osoby). Sdílí ho seznam v hlavním okně
// a formulář osoby: nová osoba se nabídne do skupiny, která je právě ve filtru („aktivní skupina“).
export type ListFilter = number | "unconnected" | "recent" | null;

export const listFilter = $state({
  /** Číslo skupiny, „unconnected“, „recent“, nebo null pro všechny osoby. */
  value: null as ListFilter,
  /** Osoby, které filtru vyhovují (null = bez filtru). */
  ids: null as Set<number> | null,
  /** Seřadit tak, jak jsou osoby v `ids` (naposledy upravené od nejnovější), dokud uživatel nezvolí jiné řazení. */
  inOrder: false,
});

/** Aktivní skupina pro novou osobu. */
export function activeGroup(): number | null {
  return typeof listFilter.value === "number" ? listFilter.value : null;
}
