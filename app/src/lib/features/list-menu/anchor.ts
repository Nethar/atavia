// Rozbalení a sbalení rodin nesmí seznamem hnout: řádek, na který se uživatel dívá, zůstane
// ve stejné výšce. Seznam se posune jen tehdy, když nad ním nebo pod ním není dost řádků.
import { tick } from "svelte";

/** Co je potřeba znát ze seznamu vykreslovaného po částech (`VirtualRows`). */
interface Rows {
  offsets: Float64Array | null;
  scrollTop: number;
}

const rowOf = (list: HTMLElement, key: string) => list.querySelector<HTMLElement>(`li[data-row="${key}"]`);
const top = (list: HTMLElement, row: HTMLElement) => row.getBoundingClientRect().top - list.getBoundingClientRect().top;

/** Řádek, který má zůstat na místě: vybraná osoba, je-li vidět, jinak první viditelná rodina. */
export function anchorRow(list: HTMLElement, selected: string): string | null {
  const groups = [...list.querySelectorAll<HTMLElement>("li.group")];
  const head = groups[0]?.offsetHeight ?? 0;
  const person = rowOf(list, selected);
  if (person && top(list, person) >= head - 1 && top(list, person) + person.offsetHeight <= list.clientHeight + 1) return selected;
  const seen = groups.filter((g) => top(list, g) < list.clientHeight - head / 2);
  // nadpis přilepený nahoře může patřit rodině, která je skoro celá odrolovaná
  const free = seen.find((g) => top(list, g) > 0.5);
  return (free ?? seen.at(-1))?.dataset.row ?? null;
}

/** Provede změnu a vrátí řádek `key` do výšky, ve které byl. */
export async function keepInPlace(list: HTMLElement | null, rows: Rows, key: string | null, indexOf: (key: string) => number, change: () => void) {
  const before = list && key ? rowOf(list, key) : null;
  if (!list || !key || !before) return change();
  const y = top(list, before);
  change();
  await tick();
  // u velkého rodokmenu se napřed vykreslí správná část; výšky řádků se upřesní až po vykreslení
  const estimate = rows.offsets?.[indexOf(key)];
  if (estimate !== undefined) list.scrollTop = estimate - y;
  for (let i = 0; i < 8; i++) {
    rows.scrollTop = list.scrollTop;
    await tick();
    const row = rowOf(list, key);
    if (!row) return;
    // přilepené nadpisy svou skutečnou polohu zakrývají
    const groups = list.querySelectorAll<HTMLElement>("li.group");
    groups.forEach((g) => (g.style.position = "static"));
    const from = list.scrollTop;
    const off = top(list, row) - y;
    if (Math.abs(off) >= 1) list.scrollTop = from + off;
    groups.forEach((g) => (g.style.position = ""));
    if (list.scrollTop === from) return;
  }
}
