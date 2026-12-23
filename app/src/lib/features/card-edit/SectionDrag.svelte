<script lang="ts">
  // Přesouvání oddílů karty tažením za nadpis. Čára ukazuje, kam oddíl dopadne; Esc tažení zruší.
  // Myš se sleduje přímo (ne přes HTML drag and drop), protože to v okně programu patří souborům.
  import { onDestroy, untrack } from "svelte";
  import { moveSection, type SectionId, type SectionLayout } from "./sections";
  import type { Slots } from "./slots";

  let {
    root,
    columns,
    head,
    slots,
    layout,
    onmove,
  }: {
    root: HTMLElement | undefined;
    /** Prvky sloupců ve stejném pořadí jako `layout`. */
    columns: HTMLElement[];
    /** Záhlaví karty: v jednom sloupci jde oddíl dát i nad něj. */
    head: HTMLElement | null;
    slots: Slots;
    layout: SectionLayout;
    onmove: (layout: SectionLayout) => void;
  } = $props();

  /** O kolik bodů se musí myš pohnout, aby to nebylo jen kliknutí na nadpis. */
  const START = 5;
  /** Pás u okraje karty, ve kterém se při tažení sama posouvá. */
  const EDGE = 48;

  type Target = { column: number; before: SectionId | null; line: { x: number; y: number; w: number } };
  let drag = $state<{ id: SectionId; node: HTMLElement; title: string; x: number; y: number } | null>(null);
  let target = $state<Target | null>(null);
  let start: { id: SectionId; node: HTMLElement; title: string; x: number; y: number; pointer: number } | null = null;
  let frame = 0;

  /** Nadpis oddílu pod myší (ne tlačítka v něm). */
  function headingAt(e: PointerEvent) {
    const from = e.target as HTMLElement;
    if (from.closest("button, a, input, select, textarea, label")) return null;
    const heading = from.closest<HTMLElement>("[data-section] > h2, [data-section] > section > h2, [data-section] > section > .head");
    const node = heading?.closest<HTMLElement>("[data-section]");
    if (!heading || !node || !root?.contains(node)) return null;
    const title = (heading.querySelector("h2") ?? heading).firstChild?.textContent?.trim() ?? "";
    return { id: node.dataset.section as SectionId, node, title };
  }

  function down(e: PointerEvent) {
    if (e.button !== 0 || drag) return;
    const found = headingAt(e);
    if (!found) return;
    start = { ...found, x: e.clientX, y: e.clientY, pointer: e.pointerId };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("keydown", key, true);
  }

  function move(e: PointerEvent) {
    if (!start || e.pointerId !== start.pointer) return;
    // tlačítko se pustilo tam, kde o tom okno nevědělo
    if (!e.buttons) return cancel();
    if (!drag) {
      if (Math.hypot(e.clientX - start.x, e.clientY - start.y) < START) return;
      drag = { id: start.id, node: start.node, title: start.title, x: e.clientX, y: e.clientY };
      start.node.classList.add("section-dragged");
      document.documentElement.classList.add("section-dragging");
      frame = requestAnimationFrame(scroll);
    }
    drag.x = e.clientX;
    drag.y = e.clientY;
    target = locate(e.clientX, e.clientY);
  }

  function locate(x: number, y: number): Target | null {
    if (!drag || !columns.length) return null;
    let column = 0;
    if (columns[0].dataset.top !== undefined) {
      const r = head?.getBoundingClientRect();
      column = r && y < r.top + r.height / 2 ? 0 : 1;
    } else {
      const distance = (c: HTMLElement) => {
        const r = c.getBoundingClientRect();
        return Math.max(r.left - x, x - r.right, 0);
      };
      columns.forEach((c, i) => {
        if (distance(c) < distance(columns[column])) column = i;
      });
    }
    const id = drag.id;
    const shown = slots.shown(column).filter((s) => s.id !== id);
    const at = shown.findIndex((s) => {
      const r = s.node.getBoundingClientRect();
      return y < r.top + Math.min(r.height / 2, 120);
    });
    const next = at < 0 ? null : shown[at];
    const previous = at < 0 ? shown.at(-1) : shown[at - 1];
    // prázdné místo nad záhlavím nemá rozměr, čára se ukáže nad záhlavím
    const box = shown.length || !head || columns[column].dataset.top === undefined ? columns[column].getBoundingClientRect() : head.getBoundingClientRect();
    const gap = parseFloat(getComputedStyle(document.documentElement).fontSize) / 2;
    const line = next
      ? next.node.getBoundingClientRect().top - gap
      : previous
        ? previous.node.getBoundingClientRect().bottom + gap
        : box.top - (columns[column].dataset.top === undefined ? 0 : gap);
    return { column, before: next?.id ?? null, line: { x: box.left, y: line, w: box.width } };
  }

  /** Posouvání karty, když je myš u jejího horního nebo dolního okraje. */
  function scroll() {
    if (!drag) return;
    let box = root?.parentElement ?? null;
    while (box && !/auto|scroll/.test(getComputedStyle(box).overflowY)) box = box.parentElement;
    if (box) {
      const r = box.getBoundingClientRect();
      const by = drag.y < r.top + EDGE ? -10 : drag.y > r.bottom - EDGE ? 10 : 0;
      if (by) {
        box.scrollTop += by;
        target = locate(drag.x, drag.y);
      }
    }
    frame = requestAnimationFrame(scroll);
  }

  function up(e: PointerEvent) {
    if (!start || e.pointerId !== start.pointer) return;
    const moved = drag && target ? moveSection(layout, drag.id, target.column, target.before) : null;
    // puštění na stejném místě nic nemění (oddíly, které osoba nemá, jsou jen v uloženém pořadí)
    const same = drag && target && isHere(drag.id, target);
    cancel();
    if (moved && !same) onmove(moved);
  }

  function isHere(id: SectionId, t: Target): boolean {
    const shown = slots.shown(t.column).map((s) => s.id);
    const at = shown.indexOf(id);
    return at >= 0 && (shown[at + 1] ?? null) === t.before;
  }

  function cancel() {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", cancel);
    window.removeEventListener("keydown", key, true);
    cancelAnimationFrame(frame);
    drag?.node.classList.remove("section-dragged");
    document.documentElement.classList.remove("section-dragging");
    start = null;
    drag = null;
    target = null;
  }

  function key(e: KeyboardEvent) {
    if (e.key !== "Escape" || !drag) return;
    e.preventDefault();
    e.stopPropagation();
    cancel();
  }

  // jiný počet sloupců (změna velikosti okna): cíl platil pro původní rozložení
  $effect(() => {
    void columns;
    untrack(cancel);
  });

  $effect(() => {
    const node = root;
    node?.addEventListener("pointerdown", down);
    return () => node?.removeEventListener("pointerdown", down);
  });
  onDestroy(cancel);
</script>

{#if drag}
  {#if target}
    <div class="line" style:left="{target.line.x}px" style:top="{target.line.y}px" style:width="{target.line.w}px" data-section-line></div>
  {/if}
  <div class="ghost" style:left="{drag.x}px" style:top="{drag.y}px">{drag.title}</div>
{/if}

<style>
  .line { position: fixed; z-index: 20; height: 4px; margin-top: -2px; border-radius: 2px; background: var(--accent); pointer-events: none; }
  .ghost {
    position: fixed; z-index: 21; transform: translate(12px, 10px); padding: 0.35rem 0.8rem; pointer-events: none; white-space: nowrap;
    border: 1px solid var(--accent); border-radius: var(--radius); background: var(--panel); color: var(--accent); box-shadow: var(--shadow-lg);
    font-size: 0.75rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase;
  }
  :global(.section-dragged) { opacity: 0.45; }
  :global(html.section-dragging), :global(html.section-dragging *) { cursor: grabbing !important; user-select: none; -webkit-user-select: none; }
</style>
