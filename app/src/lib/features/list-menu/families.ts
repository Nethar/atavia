// Rejstřík rodin v seznamu osob: nadpisy příjmení jdou sbalit, takže velký rodokmen
// začíná seznamem rodin s počty. Malý rodokmen zůstává rozbalený.
import type { ListRow } from "$lib/peopleList";

/** Nad tolik osob se rodiny samy sbalí, dokud si uživatel nezvolí sám. */
export const FOLD_FROM = 50;
const KEY = "listFamilies";

/** Zvolený stav všech rodin; `null` = podle velikosti rodokmenu. */
export function loadFolded(): boolean | null {
  const saved = localStorage.getItem(KEY);
  return saved === "closed" ? true : saved === "open" ? false : null;
}
export const saveFolded = (folded: boolean) => localStorage.setItem(KEY, folded ? "closed" : "open");

/** Nechá v seznamu nadpisy všech rodin a osoby jen z rozbalených. */
export function openRows(rows: ListRow[], isOpen: (family: string) => boolean): ListRow[] {
  let open = true;
  return rows.filter((r) => ("group" in r ? ((open = isOpen(r.family)), true) : open));
}
