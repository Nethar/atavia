<script lang="ts">
  import { tx } from "./texts";
  // Přetahovací předěl mezi panely: mění šířku panelu vlevo a pamatuje si ji.
  // Šipky vlevo/vpravo ji mění po krocích, dvojklik vrátí výchozí šířku.
  let {
    width = $bindable(),
    min = 200,
    max = 700,
    initial,
    label,
    onreset,
  }: {
    width: number;
    min?: number;
    max?: number;
    initial: number;
    label?: string;
    /** Vlastní návrat k výchozí šířce (jinak se nastaví `initial`). */
    onreset?: () => void;
  } = $props();

  let dragging = $state(false);
  let startX = 0;
  let startWidth = 0;

  const clamp = (w: number) => Math.round(Math.min(Math.max(w, min), Math.min(max, window.innerWidth - 300)));

  function down(e: PointerEvent) {
    dragging = true;
    startX = e.clientX;
    startWidth = width;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    e.preventDefault();
  }

  function move(e: PointerEvent) {
    if (dragging) width = clamp(startWidth + e.clientX - startX);
  }

  function up() {
    dragging = false;
  }

  function reset() {
    if (onreset) onreset();
    else width = clamp(initial);
  }

  function key(e: KeyboardEvent) {
    const step = e.shiftKey ? 50 : 10;
    if (e.key === "ArrowLeft") width = clamp(width - step);
    else if (e.key === "ArrowRight") width = clamp(width + step);
    else if (e.key === "Home") reset();
    else return;
    e.preventDefault();
  }
</script>

<!-- posuvný předěl (role separator s hodnotou) je podle ARIA ovládací prvek -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="splitter"
  class:dragging
  role="separator"
  aria-orientation="vertical"
  aria-label={label ?? tx().panelWidth}
  aria-valuenow={width}
  aria-valuemin={min}
  aria-valuemax={max}
  tabindex="0"
  title={tx().splitterTitle}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  ondblclick={reset}
  onkeydown={key}
></div>

<style>
  .splitter {
    width: 6px; margin: 0 -3px; flex: none; cursor: col-resize; position: relative; z-index: 2;
    background: transparent; touch-action: none;
  }
  .splitter:hover, .splitter.dragging, .splitter:focus-visible {
    background: color-mix(in srgb, var(--accent) 35%, transparent);
    outline: none;
  }
</style>
