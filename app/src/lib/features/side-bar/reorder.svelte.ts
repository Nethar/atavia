// Řazení vlastních tlačítek v levém pruhu tažením. Čára ukazuje, kam tlačítko dopadne; Esc tažení
// zruší, puštění mimo pruh nic nezmění. Myš se sleduje přímo (ne přes HTML drag and drop), protože
// to v okně programu patří souborům.
import type { ActionId } from "./actions";
import { sideBar } from "./state.svelte";

/** O kolik bodů se musí myš pohnout, aby to nebylo jen kliknutí. */
const START = 5;
/** Jak daleko vedle pruhu se ještě dá tlačítko pustit. */
const BESIDE = 60;

type Line = { x: number; y: number; w: number };

export function reorder() {
  let drag = $state<{ id: ActionId; x: number; y: number; to: number | null; line: Line | null } | null>(null);
  let start: { id: ActionId; bar: HTMLElement; x: number; y: number; pointer: number } | null = null;
  let dragged = false;

  function locate(bar: HTMLElement, id: ActionId, x: number, y: number): { to: number | null; line: Line | null } {
    const box = bar.getBoundingClientRect();
    // co se do okna nevešlo, nemá výšku
    const seen = [...bar.querySelectorAll<HTMLElement>("[data-action]")].filter((b) => b.offsetHeight);
    const others = seen.filter((b) => b.dataset.action !== id).map((b) => b.getBoundingClientRect());
    if (!others.length || x < box.left - BESIDE || x > box.right + BESIDE || y < box.top || y > box.bottom) return { to: null, line: null };
    // na „Další“: mezi schovaná tlačítka
    const more = bar.querySelector<HTMLElement>("[data-more-actions]")?.getBoundingClientRect();
    if (more?.height && y > more.top + more.height / 2) return { to: seen.length, line: { x: box.left + 3, y: more.bottom + 2, w: box.width - 6 } };
    let at = others.findIndex((r) => y < r.top + r.height / 2);
    // schované tlačítko puštěné pod posledním viditelným by zůstalo schované
    if (at < 0 && others.length === seen.length) at = others.length - 1;
    const to = at < 0 ? others.length : at;
    const lineY = at < 0 ? others[others.length - 1].bottom + 2 : others[at].top - 2;
    return { to, line: { x: box.left + 3, y: lineY, w: box.width - 6 } };
  }

  function move(e: PointerEvent) {
    if (!start || e.pointerId !== start.pointer) return;
    // tlačítko myši se pustilo tam, kde o tom okno nevědělo
    if (!e.buttons) return cancel();
    if (!drag && Math.hypot(e.clientX - start.x, e.clientY - start.y) < START) return;
    dragged = true;
    drag = { id: start.id, x: e.clientX, y: e.clientY, ...locate(start.bar, start.id, e.clientX, e.clientY) };
  }

  function up(e: PointerEvent) {
    if (!start || e.pointerId !== start.pointer) return;
    const done = drag;
    cancel();
    if (done && done.to !== null) sideBar.moveAction(done.id, done.to);
  }

  function key(e: KeyboardEvent) {
    if (e.key !== "Escape" || !drag) return;
    e.preventDefault();
    e.stopPropagation();
    cancel();
  }

  function cancel() {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", cancel);
    window.removeEventListener("keydown", key, true);
    document.documentElement.classList.remove("action-dragging");
    start = null;
    drag = null;
  }

  return {
    get drag() {
      return drag;
    },
    down(e: PointerEvent, id: ActionId, bar: HTMLElement) {
      if (e.button !== 0) return;
      cancel();
      dragged = false;
      start = { id, bar, x: e.clientX, y: e.clientY, pointer: e.pointerId };
      document.documentElement.classList.add("action-dragging");
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
      window.addEventListener("pointercancel", cancel);
      window.addEventListener("keydown", key, true);
    },
    /** Kliknutí, které přišlo jen jako konec tažení (z klávesnice má `detail` 0). */
    isDrop: (e: MouseEvent) => dragged && e.detail > 0,
    cancel,
  };
}
