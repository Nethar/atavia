<script lang="ts" module>
  /** Okraj kolem stromu, aby šlo krajní box odsunout od hrany okna. „Celý strom“ nechá
   *  stejný okraj, aby se po něm posuvníky neukázaly (strom je celý vidět). */
  export const SCROLL_PAD = 60;
</script>

<script lang="ts">
  // Posuvníky plochy stromu: ukazují, kde v celém stromu je okno, a tažením nebo
  // kliknutím do dráhy strom posunou. Strom se dál posouvá i tažením myší a kolečkem.
  type Bounds = { minX: number; minY: number; width: number; height: number };

  let {
    bounds,
    scale,
    tx = $bindable(),
    ty = $bindable(),
    width,
    height,
  }: {
    /** Rozměry obsahu v souřadnicích stromu. */
    bounds: Bounds | null;
    scale: number;
    tx: number;
    ty: number;
    /** Velikost okna plochy v px. */
    width: number;
    height: number;
  } = $props();

  const PAD = SCROLL_PAD;
  const MIN_THUMB = 28;

  type Axis = { lo: number; hi: number; start: number; size: number; show: boolean };
  function axis(min: number, len: number, shift: number, view: number): Axis {
    const a = (min - PAD) * scale + shift;
    const b = (min + len + PAD) * scale + shift;
    const lo = Math.min(a, 0);
    const hi = Math.max(b, view);
    const span = Math.max(hi - lo, view + 1);
    const size = Math.min(view, Math.max(MIN_THUMB, (view / span) * view));
    // poloha palce: 0 = okno na začátku obsahu, view − size = na konci
    const start = (-lo / (span - view)) * (view - size);
    return { lo, hi, start, size, show: a < -0.5 || b > view + 0.5 };
  }
  const h = $derived(bounds ? axis(bounds.minX, bounds.width, tx, width) : null);
  const v = $derived(bounds ? axis(bounds.minY, bounds.height, ty, height) : null);

  let drag: { dir: "h" | "v"; from: number; shift: number; ratio: number } | null = null;
  function down(e: PointerEvent, dir: "h" | "v") {
    const a = dir === "h" ? h! : v!;
    const view = dir === "h" ? width : height;
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    // posun palce o 1 px = posun stromu o tolik px, kolik je celek větší než dráha
    drag = { dir, from: dir === "h" ? e.clientX : e.clientY, shift: dir === "h" ? tx : ty, ratio: (a.hi - a.lo - view) / Math.max(1, view - a.size) };
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const d = (drag.dir === "h" ? e.clientX : e.clientY) - drag.from;
    if (drag.dir === "h") tx = drag.shift - d * drag.ratio;
    else ty = drag.shift - d * drag.ratio;
  }
  function up() {
    drag = null;
  }
  /** Klik do dráhy posune o stránku směrem ke kliknutí. */
  function page(e: PointerEvent, dir: "h" | "v") {
    if (e.target !== e.currentTarget) return;
    e.stopPropagation();
    const a = dir === "h" ? h! : v!;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const at = dir === "h" ? e.clientX - rect.left : e.clientY - rect.top;
    const step = (dir === "h" ? width : height) * 0.8;
    const delta = at < a.start ? step : -step;
    if (dir === "h") tx += delta;
    else ty += delta;
  }
</script>

{#if h?.show}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="track h" onpointerdown={(e) => page(e, "h")}>
    <div class="thumb" style:left="{h.start}px" style:width="{h.size}px" onpointerdown={(e) => down(e, "h")} onpointermove={move} onpointerup={up} onpointercancel={up}></div>
  </div>
{/if}
{#if v?.show}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="track v" onpointerdown={(e) => page(e, "v")}>
    <div class="thumb" style:top="{v.start}px" style:height="{v.size}px" onpointerdown={(e) => down(e, "v")} onpointermove={move} onpointerup={up} onpointercancel={up}></div>
  </div>
{/if}

<style>
  .track { position: absolute; z-index: 3; }
  .track.h { left: 0; right: 12px; bottom: 0; height: 12px; }
  .track.v { top: 0; bottom: 12px; right: 0; width: 12px; }
  .thumb {
    position: absolute; box-sizing: border-box; border-radius: 6px; background: color-mix(in srgb, var(--muted) 45%, transparent);
    border: 2px solid transparent; background-clip: padding-box; cursor: default;
  }
  .thumb:hover { background-color: color-mix(in srgb, var(--muted) 70%, transparent); }
  .h .thumb { top: 0; bottom: 0; }
  .v .thumb { left: 0; right: 0; }
</style>
