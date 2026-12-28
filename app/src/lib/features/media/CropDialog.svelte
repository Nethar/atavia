<script lang="ts" module>
  /** Fotka, ze které se dělá portrét: soubor na disku, nebo médium v rodokmenu. */
  export type CropSource = { path: string } | { media: number; title: string };
</script>

<script lang="ts">
  // Portrét z fotky: použít celou fotku, nebo jen výřez (obličej z fotky, kde je víc lidí).
  // Rámeček se sám nastaví na obličej osoby, je-li na fotce označená, jinak na největší nalezený.
  // Výřez se uloží jako nový obrázek; původní fotka se nemění ani se kvůli němu nevkládá.
  import { t } from "$lib/i18n";
  import Modal from "$lib/Modal.svelte";
  import type { PortraitChange } from "$lib/types";
  import { faces, type FaceRect } from "../faces/api";
  import { api, imageUrl, prefs, sameWhere, stem } from "./api";
  import { aroundFace, dragged, fit, heightOf, RATIO, render, scaled, whole as wholeCrop, type Crop } from "./crop";
  import { chooseShrink } from "./shrink.svelte";
  import { tx } from "./texts";

  let {
    person,
    source,
    whole = true,
    onpick,
    onclose,
  }: {
    /** Osoba, jejíž označený obličej se má předvybrat (nová osoba ještě žádnou nemá). */
    person: number | null;
    source: CropSource;
    /** Nabídnout i celou fotku (ne, když už portrétem je). */
    whole?: boolean;
    onpick: (change: PortraitChange) => void;
    onclose: () => void;
  } = $props();

  let src = $state<string | null>(null);
  let failed = $state(false);
  /** Zjišťuje se, jestli by fotka z disku šla uložit úsporněji. */
  let busy = $state(false);
  let img = $state<HTMLImageElement | null>(null);
  let stage = $state<HTMLDivElement | null>(null);
  let size = $state<{ w: number; h: number } | null>(null);
  let crop = $state<Crop | null>(null);
  let found = $state<FaceRect[]>([]);
  /** Fotka z disku, která už v rodokmenu je: kde (celá se podruhé neuloží). */
  let known = $state<string | null>(null);
  /** Uživatel už rámečkem hnul: nalezené obličeje ho nepřesunou. */
  let touched = false;
  /** Tah myší: posun rámečku, nebo změna velikosti od pevného rohu. */
  let drag: { dx: number; dy: number } | { ax: number; ay: number } | null = null;

  $effect(() => {
    let url: string | null = null;
    let alive = true;
    if ("media" in source) src = imageUrl(source.media);
    else
      api.preview(source.path).then(
        (bytes) => {
          if (!alive) return;
          url = URL.createObjectURL(new Blob([bytes]));
          src = url;
        },
        () => (failed = true),
      );
    return () => {
      alive = false;
      if (url) URL.revokeObjectURL(url);
    };
  });

  $effect(() => {
    if (!whole || "media" in source) return;
    let alive = true;
    api.check([source.path], prefs().link, person).then(
      ([c]) => {
        if (alive && c?.same) known = sameWhere(c.same);
      },
      () => {},
    );
    return () => (alive = false);
  });

  async function loaded() {
    if (!img || !src) return;
    const [w, h] = [img.naturalWidth, img.naturalHeight];
    if (!w || !h) {
      failed = true;
      return;
    }
    size = { w, h };
    crop = wholeCrop(w, h);
    const [tags, detected] = await Promise.all([
      "media" in source ? faces.list(source.media).catch(() => []) : [],
      faces.detect(src).catch(() => []),
    ]);
    found = detected.map((d) => d.rect);
    const own = tags.find((f) => f.person.id === person)?.rect;
    const largest = [...found].sort((a, b) => b.w * b.h - a.w * a.h)[0];
    const face = own ?? largest;
    if (face && !touched) crop = aroundFace(face, w, h);
  }

  function point(e: PointerEvent): { x: number; y: number } {
    const r = stage!.getBoundingClientRect();
    return {
      x: Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) * size!.w,
      y: Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)) * size!.h,
    };
  }

  function down(e: PointerEvent) {
    if (e.button !== 0 || !crop || !size || !stage) return;
    e.preventDefault();
    stage.setPointerCapture?.(e.pointerId);
    touched = true;
    const p = point(e);
    const corner = (e.target as HTMLElement).dataset.corner;
    if (corner) {
      // pevný je protější roh
      drag = {
        ax: corner.includes("w") ? crop.x + crop.w : crop.x,
        ay: corner.includes("n") ? crop.y + heightOf(crop) : crop.y,
      };
    } else if ((e.target as HTMLElement).closest(".crop")) drag = { dx: p.x - crop.x, dy: p.y - crop.y };
    else {
      // klik nebo tah mimo rámeček ho sem přesune
      drag = { dx: crop.w / 2, dy: heightOf(crop) / 2 };
      move(e);
    }
  }

  function move(e: PointerEvent) {
    if (!drag || !crop || !size) return;
    const p = point(e);
    crop =
      "ax" in drag
        ? dragged(drag.ax, drag.ay, p.x, p.y, size.w, size.h)
        : fit({ x: p.x - drag.dx, y: p.y - drag.dy, w: crop.w }, size.w, size.h);
  }

  function zoom(factor: number) {
    if (!crop || !size) return;
    touched = true;
    crop = scaled(crop, factor, size.w, size.h);
  }

  // kolečko mění velikost rámečku, okno se přitom nesmí posouvat (proto ne pasivní posluchač)
  $effect(() => {
    const node = stage;
    if (!node) return;
    const onwheel = (e: WheelEvent) => {
      e.preventDefault();
      zoom(Math.exp(Math.max(-60, Math.min(60, e.deltaY)) * 0.002));
    };
    node.addEventListener("wheel", onwheel, { passive: false });
    return () => node.removeEventListener("wheel", onwheel);
  });

  function onkeydown(e: KeyboardEvent) {
    if (!crop || !size || e.ctrlKey || e.metaKey || e.altKey) return;
    const step = size.w * (e.shiftKey ? 0.05 : 0.01);
    const by = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (by) crop = fit({ ...crop, x: crop.x + by[0], y: crop.y + by[1] }, size.w, size.h);
    else if (e.key === "+" || e.key === "=") zoom(1.05);
    else if (e.key === "-") zoom(1 / 1.05);
    else return;
    touched = true;
    e.preventDefault();
  }

  function choose(f: FaceRect) {
    if (!size) return;
    touched = true;
    crop = aroundFace(f, size.w, size.h);
  }

  function useCrop() {
    if (!img || !crop) return;
    const title = "media" in source ? source.title : stem(source.path);
    try {
      onpick({ image: { data: render(img, crop), title } });
    } catch {
      failed = true;
    }
  }

  async function useWhole() {
    if ("media" in source) return onpick({ media: source.media });
    const { path } = source;
    const { link } = prefs();
    busy = true;
    const shrink = !link && (await chooseShrink([path], [path])).includes(path);
    busy = false;
    onpick({ file: { path, link, shrink } });
  }

  const pct = (v: number) => `${(v * 100).toFixed(3)}%`;
</script>

<Modal title={tx().cropTitle} {onclose} wide>
  {#if known !== null}<p class="same" role="status">{tx().sameWhole(known)}</p>{/if}
  {#if failed}
    <p class="muted">{tx().cropFailed}</p>
  {:else}
    <div class="layout">
      <div class="side">
        <div class="preview" aria-hidden="true">
          {#if src && size && crop}
            <img
              {src}
              alt=""
              style:width={pct(size.w / crop.w)}
              style:height={pct(size.h / heightOf(crop))}
              style:left={pct(-crop.x / crop.w)}
              style:top={pct(-crop.y / heightOf(crop))}
            />
          {/if}
        </div>
        <p class="muted small">{tx().cropHint}</p>
        {#if found.length > 1}<p class="muted small">{tx().cropFaces}</p>{/if}
        <p class="muted small">{whole ? tx().cropKeeps : tx().cropReplaces}</p>
      </div>
      <div class="area">
        {#if src}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="stage"
            bind:this={stage}
            style:aspect-ratio={size ? size.w / size.h : RATIO}
            style:max-width={size ? `calc(60vh * ${size.w / size.h})` : undefined}
            onpointerdown={down}
            onpointermove={move}
            onpointerup={() => (drag = null)}
            onpointercancel={() => (drag = null)}
          >
            <img bind:this={img} {src} crossorigin="anonymous" alt="" draggable="false" onload={loaded} onerror={() => (failed = true)} />
            {#if crop && size}
              <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
              <div
                class="crop"
                role="application"
                aria-label={tx().cropFrame}
                tabindex="0"
                {onkeydown}
                style:left={pct(crop.x / size.w)}
                style:top={pct(crop.y / size.h)}
                style:width={pct(crop.w / size.w)}
                style:height={pct(heightOf(crop) / size.h)}
              >
                {#each ["nw", "ne", "sw", "se"] as corner (corner)}<span class="corner {corner}" data-corner={corner}></span>{/each}
              </div>
              {#if found.length > 1}
                {#each found as f, i (i)}
                  <button
                    class="face"
                    title={tx().cropFace}
                    aria-label={tx().cropFace}
                    style:left={pct(f.x)}
                    style:top={pct(f.y)}
                    style:width={pct(f.w)}
                    style:height={pct(f.h)}
                    class:inside={f.x * size.w >= crop.x && (f.x + f.w) * size.w <= crop.x + crop.w && f.y * size.h >= crop.y && (f.y + f.h) * size.h <= crop.y + heightOf(crop)}
                    onpointerdown={(e) => e.stopPropagation()}
                    onclick={() => choose(f)}
                  ></button>
                {/each}
              {/if}
            {/if}
          </div>
        {/if}
      </div>
    </div>
  {/if}

  {#snippet footer()}
    <button onclick={onclose}>{t().common.cancel}</button>
    <span style="flex: 1"></span>
    {#if whole}<button onclick={useWhole} disabled={busy}>{tx().useWhole}</button>{/if}
    <button class="primary" onclick={useCrop} disabled={!crop || failed}>{tx().useCrop}</button>
  {/snippet}
</Modal>

<style>
  .layout { display: grid; grid-template-columns: 13rem minmax(0, 1fr); gap: 1.25rem; align-items: start; }
  .preview {
    position: relative; width: 9.6rem; height: 12rem; overflow: hidden; border-radius: var(--radius-portrait);
    background: color-mix(in srgb, var(--muted) 18%, transparent);
  }
  .preview img { position: absolute; max-width: none; }
  .area { display: flex; justify-content: center; min-height: 12rem; }
  .stage { position: relative; width: 100%; overflow: hidden; user-select: none; -webkit-user-select: none; touch-action: none; align-self: start; border-radius: 0.3rem; }
  .stage img { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  /* okolí rámečku ztmaví velký stín */
  .crop { position: absolute; box-sizing: border-box; border: 2px solid #fff; box-shadow: 0 0 0 200vmax rgb(0 0 0 / 0.55); cursor: move; }
  .crop:focus-visible { outline: 2px solid var(--accent); }
  .corner { position: absolute; width: 0.85rem; height: 0.85rem; background: #fff; border-radius: 50%; box-shadow: 0 0 2px #000; }
  .corner::after { content: ""; position: absolute; inset: -0.4rem; }
  .nw { left: -0.45rem; top: -0.45rem; cursor: nwse-resize; }
  .se { right: -0.45rem; bottom: -0.45rem; cursor: nwse-resize; }
  .ne { right: -0.45rem; top: -0.45rem; cursor: nesw-resize; }
  .sw { left: -0.45rem; bottom: -0.45rem; cursor: nesw-resize; }
  .face { position: absolute; padding: 0; background: transparent; border: 2px dashed #ffd54a; border-radius: 0.2rem; cursor: pointer; }
  .face:hover, .face:focus-visible { background: #ffd54a33; }
  /* obličej uvnitř rámečku nesmí překážet posouvání */
  .face.inside { display: none; }
  .same {
    margin: 0 0 0.8rem; padding: 0.35rem 0.6rem; border-radius: 0.35rem; font-size: 0.85rem;
    border-left: 3px solid var(--accent); background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; margin: 0.6rem 0 0; }
  @media (max-width: 40rem) { .layout { grid-template-columns: 1fr; } }
</style>
