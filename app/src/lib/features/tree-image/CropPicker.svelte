<script lang="ts">
  // Označení výřezu stromu nebo vějíře: tažením, nebo kliknutím do dvou protilehlých rohů.
  // Leží přes plochu stromu, takže se přitom nic neoznačí ani neposune. Esc a pravé tlačítko ruší.
  import type { Crop } from "./size";
  import { tx } from "./texts";

  let {
    area,
    view,
    oncrop,
    onclose,
    onwheel,
  }: {
    /** Plocha stromu, přes kterou se výřez označuje. */
    area: SVGSVGElement;
    /** Posun a přiblížení plochy. */
    view: { tx: number; ty: number; scale: number };
    /** Označený výřez v souřadnicích rozvržení. */
    oncrop: (crop: Crop) => void;
    onclose: () => void;
    /** Kolečko dál posouvá a přibližuje, dokud není označený první roh. */
    onwheel: (e: WheelEvent) => void;
  } = $props();

  /** Menší pohyb myši je kliknutí, menší výřez omyl. */
  const MIN = 6;
  // okno se při změně velikosti zruší, takže místo plochy stačí zjistit jednou
  // svelte-ignore state_referenced_locally
  const box = area.getBoundingClientRect();
  let from = $state<[number, number] | null>(null);
  let to = $state<[number, number]>([0, 0]);
  const rect = $derived(
    from && { x: Math.min(from[0], to[0]), y: Math.min(from[1], to[1]), w: Math.abs(from[0] - to[0]), h: Math.abs(from[1] - to[1]) },
  );

  /** Místo ukazatele na ploše; mimo ni se vezme její okraj. */
  function at(e: PointerEvent): [number, number] {
    const clamp = (v: number, max: number) => Math.min(max, Math.max(0, v));
    return [clamp(e.clientX - box.left, box.width), clamp(e.clientY - box.top, box.height)];
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    to = at(e);
    from ??= to;
  }
  function up(e: PointerEvent) {
    if (e.button !== 0 || !from) return;
    to = at(e);
    // bez pohybu je to první roh, druhý přijde dalším kliknutím
    if (!rect || rect.w < MIN || rect.h < MIN) return;
    const { x, y, w, h } = rect;
    onclose();
    oncrop({ x: (x - view.tx) / view.scale, y: (y - view.ty) / view.scale, w: w / view.scale, h: h / view.scale });
  }
</script>

<svelte:window
  onresize={onclose}
  onkeydowncapture={(e) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    onclose();
  }}
/>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="crop"
  data-tree-crop
  style:left="{box.left}px"
  style:top="{box.top}px"
  style:width="{box.width}px"
  style:height="{box.height}px"
  onpointerdown={down}
  onpointermove={(e) => (to = at(e))}
  onpointerup={up}
  onpointercancel={onclose}
  oncontextmenu={(e) => { e.preventDefault(); onclose(); }}
  onwheel={(e) => (from ? e.preventDefault() : onwheel(e))}
>
  {#if rect}<div class="frame" style:left="{rect.x}px" style:top="{rect.y}px" style:width="{rect.w}px" style:height="{rect.h}px"></div>{/if}
  <p>{from ? tx().cropSecond : tx().cropHint}</p>
</div>

<style>
  .crop { position: fixed; z-index: 20; overflow: hidden; cursor: crosshair; touch-action: none; user-select: none; -webkit-user-select: none; }
  /* ztmavení okolí výřezu je stín rámečku */
  .frame { position: absolute; box-sizing: border-box; border: 2px solid var(--accent); box-shadow: 0 0 0 9999px rgb(0 0 0 / 0.35); }
  p {
    position: absolute; top: 0.75rem; left: 50%; transform: translateX(-50%); margin: 0; padding: 0.4rem 0.8rem; width: max-content; max-width: 90%;
    background: var(--panel); color: var(--text); border: 1px solid var(--border-strong); border-radius: var(--radius-chip); box-shadow: var(--shadow-sm);
    font-size: 0.9rem; pointer-events: none;
  }
</style>
