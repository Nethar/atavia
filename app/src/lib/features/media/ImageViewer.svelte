<script lang="ts">
  // Vestavěný prohlížeč fotek přes celé okno: přiblížení kolečkem a tlačítky, posun tažením,
  // klepnutí a Esc zavře, pravé tlačítko nabídne kopírování, šipky ← → listují. Soubor, který program zobrazit neumí, nabídne
  // otevřít v jiném programu.
  import { untrack } from "svelte";
  import ContextMenu from "$lib/ContextMenu.svelte";
  import { api, caption, copyPhoto, errorText, imageUrl, isViewable } from "./api";
  import { vx } from "./viewerTexts";
  import type { ImageFrame } from "$lib/types";

  let {
    id,
    ids = [],
    version = 0,
    frames = [],
    onerror,
    onclose,
  }: {
    id: number;
    /** Fotky, mezi kterými jde listovat šipkami (bez nich jen jedna). */
    ids?: number[];
    version?: number;
    /** Červené rámečky zápisů na fotkách. */
    frames?: ImageFrame[];
    onerror: (message: string) => void;
    /** Zavření; dostane fotku, na které prohlížení skončilo. */
    onclose: (last: number) => void;
  } = $props();

  let current = $state(untrack(() => id));
  const list = $derived(ids.length ? ids : [id]);
  const index = $derived(list.indexOf(current));
  const frame = $derived(frames.find((f) => f.media === current));

  let stage = $state<HTMLDivElement | null>(null);
  let dialog = $state<HTMLDivElement | null>(null);
  let natural = $state({ w: 0, h: 0 });
  let failed = $state(false);
  /** Měřítko (1 = skutečná velikost) a posun středu fotky od středu plochy v bodech obrazovky. */
  let scale = $state(1);
  let fitScale = $state(1);
  let pan = $state({ x: 0, y: 0 });
  let drag: { x: number; y: number; px: number; py: number } | null = null;
  let dragging = $state(false);
  /** Poslední stisk byl tažení, následující klepnutí tedy nezavírá. */
  let dragged = false;

  const MIN = 0.05;
  const MAX = 8;

  /** Velikost plochy, do které se fotka naposledy přizpůsobila. */
  let fitted = { w: 0, h: 0 };

  function fit() {
    if (!stage || !natural.w) return;
    const r = stage.getBoundingClientRect();
    fitted = { w: r.width, h: r.height };
    fitScale = Math.min(1, (r.width - 32) / natural.w, (r.height - 32) / natural.h);
    scale = fitScale;
    pan = { x: 0, y: 0 };
  }

  function onload(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    natural = { w: img.naturalWidth, h: img.naturalHeight };
    failed = false;
    fit();
  }

  /** Přiblíží kolem bodu (x, y) v plochách obrazovky (výchozí střed plochy). */
  function zoomTo(next: number, x?: number, y?: number) {
    next = Math.min(MAX, Math.max(Math.min(MIN, fitScale), next));
    if (stage && x !== undefined && y !== undefined) {
      const r = stage.getBoundingClientRect();
      const cx = x - r.left - r.width / 2;
      const cy = y - r.top - r.height / 2;
      const k = next / scale;
      pan = { x: cx - (cx - pan.x) * k, y: cy - (cy - pan.y) * k };
    } else {
      const k = next / scale;
      pan = { x: pan.x * k, y: pan.y * k };
    }
    scale = next;
  }

  function onwheel(e: WheelEvent) {
    e.preventDefault();
    zoomTo(scale * Math.exp(-e.deltaY * 0.0015), e.clientX, e.clientY);
  }

  function ondown(e: PointerEvent) {
    if (e.button !== 0) return;
    drag = { x: e.clientX, y: e.clientY, px: pan.x, py: pan.y };
    dragged = false;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function onmove(e: PointerEvent) {
    if (!drag) return;
    // nepatrný pohyb při klepnutí ještě není tažení
    if (!dragged && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 5) return;
    dragged = dragging = true;
    pan = { x: drag.px + e.clientX - drag.x, y: drag.py + e.clientY - drag.y };
  }
  function onup() {
    drag = null;
    dragging = false;
  }

  const DOUBLE = 400;
  const opened = performance.now();

  /** Klepnutí zavře hned. Dvojklik je pro prohlížeč jedno klepnutí: ten na malé fotce ji jen
   *  zvětší a ten na zvětšené ji jen zavře (druhé klepnutí by ji pod ním znovu otevřelo). */
  function onclick(e: MouseEvent) {
    if (failed || menu || dragged || performance.now() - opened < DOUBLE || (e.target as HTMLElement).closest("button")) return;
    const second = (x: MouseEvent) => {
      if (Math.hypot(x.clientX - e.clientX, x.clientY - e.clientY) > 5) return;
      x.preventDefault();
      x.stopPropagation();
    };
    window.addEventListener("click", second, true);
    setTimeout(() => window.removeEventListener("click", second, true), DOUBLE);
    close();
  }

  let menu = $state<{ x: number; y: number } | null>(null);
  /** Jak dopadlo kopírování, v horní liště. */
  let status = $state("");
  let statusTimer: ReturnType<typeof setTimeout> | undefined;

  function oncontextmenu(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    onup();
    if (!failed && natural.w) menu = { x: e.clientX, y: e.clientY };
  }

  async function copy() {
    clearTimeout(statusTimer);
    status = vx().copying;
    try {
      await copyPhoto(imageUrl(current, version));
      status = vx().copied;
    } catch {
      status = vx().copyFailed;
    }
    statusTimer = setTimeout(() => (status = ""), 4000);
  }

  function go(delta: number) {
    const next = list[index + delta];
    if (next === undefined) return;
    current = next;
    natural = { w: 0, h: 0 };
    failed = false;
  }

  async function openExternally() {
    try {
      await api.open(current);
    } catch (e) {
      onerror(errorText(e));
    }
  }

  const close = () => onclose(current);

  // popisek fotky a zda jde zobrazit (u dokumentu nebo videa jen nabídka jiného programu)
  let title = $state("");
  $effect(() => {
    const at = current;
    api
      .detail(at)
      .then((d) => {
        if (at !== current) return;
        title = caption(d.item);
        if (!isViewable(d.item)) failed = true;
      })
      .catch(() => {});
  });

  function onkeydown(e: KeyboardEvent) {
    // klávesy patří prohlížeči jen tehdy, když je nejvrchnějším oknem
    const open = document.querySelectorAll('[role="dialog"][aria-modal="true"]');
    if (open[open.length - 1] !== dialog) return;
    if (menu && e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      menu = null;
      return;
    }
    const keys: Record<string, () => void> = {
      Escape: close,
      ArrowLeft: () => go(-1),
      ArrowRight: () => go(1),
      "+": () => zoomTo(scale * 1.25),
      "=": () => zoomTo(scale * 1.25),
      "-": () => zoomTo(scale / 1.25),
      "0": fit,
      "1": () => zoomTo(1),
    };
    const action = keys[e.key];
    if (!action || e.ctrlKey || e.metaKey || e.altKey) return;
    e.preventDefault();
    e.stopPropagation();
    action();
  }

  $effect(() => {
    if (!stage) return;
    // první hlášení přijde hned po otevření, i když se velikost nezměnila: přiblížení nesmí zrušit
    const ro = new ResizeObserver(() => {
      const r = stage?.getBoundingClientRect();
      if (r && (r.width !== fitted.w || r.height !== fitted.h)) fit();
    });
    ro.observe(stage);
    return () => ro.disconnect();
  });
</script>

<!-- zachytávání: Esc a šipky nesmí dojít k oknu fotky pod prohlížečem -->
<svelte:window onkeydowncapture={onkeydown} />

<div class="viewer" role="dialog" aria-modal="true" aria-label={vx().title} bind:this={dialog}>
  <div class="bar">
    <span class="caption" title={title}>{title}</span>
    {#if list.length > 1}<span class="count">{vx().counter(index + 1, list.length)}</span>{/if}
    <span class="status" role="status">{status}</span>
    <span class="spacer"></span>
    <button onclick={() => zoomTo(scale / 1.25)} title={vx().zoomOut} aria-label={vx().zoomOut} disabled={failed}>−</button>
    <span class="pct" title={vx().hint}>{Math.round(scale * 100)} %</span>
    <button onclick={() => zoomTo(scale * 1.25)} title={vx().zoomIn} aria-label={vx().zoomIn} disabled={failed}>+</button>
    <button onclick={fit} title={vx().fit} disabled={failed}>⤢</button>
    <button onclick={() => zoomTo(1)} title={vx().actual} disabled={failed}>1:1</button>
    <button onclick={openExternally}>{vx().openExternal}</button>
    <button class="close" onclick={close} title={vx().close} aria-label={vx().close}>✕</button>
  </div>
  <!-- klávesnicí zavře Esc -->
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div
    class="stage"
    class:dragging
    class:closes={!failed}
    bind:this={stage}
    {onwheel}
    onpointerdown={ondown}
    onpointermove={onmove}
    onpointerup={onup}
    onpointercancel={onup}
    {onclick}
    {oncontextmenu}
  >
    {#if failed}
      <div class="failed">
        <p>{vx().cannotShow}</p>
        <button onclick={openExternally}>{vx().openExternal}</button>
      </div>
    {:else}
      {#key current}
        <img
          src={imageUrl(current, version)}
          alt={title}
          draggable="false"
          {onload}
          onerror={() => (failed = true)}
          style:transform="translate(-50%, -50%) translate({pan.x}px, {pan.y}px) scale({scale})"
          style:visibility={natural.w ? "visible" : "hidden"}
        />
        {#if frame && natural.w}
          {@const w = (frame.width / 1e6) * natural.w * scale}
          {@const h = (frame.height / 1e6) * natural.h * scale}
          <div
            class="mark"
            style:width="{w}px"
            style:height="{h}px"
            style:left="calc(50% + {pan.x + (frame.left / 1e6 - 0.5) * natural.w * scale}px)"
            style:top="calc(50% + {pan.y + (frame.top / 1e6 - 0.5) * natural.h * scale}px)"
          ></div>
        {/if}
      {/key}
    {/if}
    {#if list.length > 1}
      <button class="nav prev" onclick={() => go(-1)} onpointerdown={(e) => e.stopPropagation()} disabled={index <= 0} title={vx().previous} aria-label={vx().previous}>‹</button>
      <button class="nav next" onclick={() => go(1)} onpointerdown={(e) => e.stopPropagation()} disabled={index >= list.length - 1} title={vx().next} aria-label={vx().next}>›</button>
    {/if}
  </div>
</div>

{#if menu}<ContextMenu {...menu} items={[{ label: vx().copy, action: copy }]} onclose={() => (menu = null)} />{/if}

<style>
  .viewer {
    position: fixed; inset: 0; z-index: 40; display: flex; flex-direction: column;
    background: rgba(17, 17, 20, 0.94); color: #f3f4f6;
  }
  .bar { display: flex; align-items: center; gap: 0.4rem; padding: 0.5rem 0.8rem; background: rgba(0, 0, 0, 0.35); }
  .bar button { background: rgba(255, 255, 255, 0.1); color: inherit; border-color: rgba(255, 255, 255, 0.2); }
  .bar button:hover:not(:disabled) { background: rgba(255, 255, 255, 0.2); }
  .caption { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; font-weight: 600; }
  .count, .pct { color: #c7cad1; font-size: 0.85rem; font-variant-numeric: tabular-nums; }
  .pct { min-width: 3.4rem; text-align: center; }
  .status { white-space: nowrap; font-size: 0.85rem; }
  .spacer { flex: 1; }
  .stage { position: relative; flex: 1; overflow: hidden; touch-action: none; }
  .stage.closes { cursor: zoom-out; }
  .stage.dragging { cursor: grabbing; }
  .stage img {
    position: absolute; left: 50%; top: 50%; max-width: none; transform-origin: center;
    user-select: none; -webkit-user-select: none; image-rendering: auto; box-shadow: 0 4px 24px rgba(0, 0, 0, 0.5);
  }
  .mark { position: absolute; box-sizing: border-box; border: 3px solid #ff3b30; border-radius: 2px; pointer-events: none; }
  .nav {
    position: absolute; top: 50%; transform: translateY(-50%); width: 3rem; height: 4.5rem;
    font-size: 2.2rem; line-height: 1; border-radius: 0.6rem; cursor: pointer;
    background: rgba(0, 0, 0, 0.35); color: #fff; border: 1px solid rgba(255, 255, 255, 0.2);
  }
  .nav:disabled { opacity: 0.25; cursor: default; }
  .prev { left: 0.8rem; }
  .next { right: 0.8rem; }
  .failed { position: absolute; inset: 0; display: grid; place-content: center; gap: 0.8rem; text-align: center; }
  .failed button { justify-self: center; }
</style>
