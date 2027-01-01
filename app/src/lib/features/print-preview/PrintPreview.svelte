<script lang="ts">
  // Náhled papíru v okně Tisk a export: strom tak, jak vyjde na jednom listu, na listech
  // slepených k sobě (s čarami spojů a čísly stránek), nebo na plakátu vedle listu A4.
  import { locale } from "$lib/i18n";
  import type { PrintGeometry, PrintMode } from "./geometry";
  import { tx } from "./texts";

  let {
    geometry: g,
    mode,
    image,
    failed = false,
    bare = false,
  }: {
    geometry: PrintGeometry;
    mode: PrintMode;
    /** Adresa obrázku stromu; null = ještě se připravuje. */
    image: string | null;
    failed?: boolean;
    /** Jen obrázek stromu bez papíru (ukládá se PNG). */
    bare?: boolean;
  } = $props();

  let boxW = $state(0);
  let boxH = $state(0);

  const A4 = { w: 210, h: 297 };
  /** Mezera mezi plakátem a listem A4 pro srovnání (mm na papíru se násobí měřítkem náhledu). */
  const GAP = 10;
  /** Místo pro popisky rozměrů nahoře a vlevo. */
  const LABEL = 22;
  const EDGE = 8;

  const area = $derived(bare ? { x: g.content.x, y: g.content.y, w: g.content.w, h: g.content.h } : { x: 0, y: 0, w: g.width, h: g.height });
  const sized = $derived(!bare && mode !== "fit");
  /** U velkého plakátu list A4 vedle, aby bylo poznat, jak je velký. */
  const compare = $derived(!bare && mode === "poster" && g.width * g.height > 2.5 * A4.w * A4.h);
  const k = $derived.by(() => {
    const pad = sized ? LABEL : EDGE;
    const w = boxW - pad - EDGE - (compare ? GAP : 0);
    const h = boxH - pad - EDGE;
    return Math.max(0, Math.min(w / (area.w + (compare ? A4.w : 0)), h / Math.max(area.h, compare ? A4.h : 0)));
  });
  const totalW = $derived(area.w * k + (compare ? GAP + A4.w * k : 0));
  const x0 = $derived((boxW - totalW + (sized ? LABEL - EDGE : 0)) / 2);
  const y0 = $derived((boxH - area.h * k + (sized ? LABEL - EDGE : 0)) / 2);

  const cm = (mm: number) => `${(mm / 10).toLocaleString(locale(), { maximumFractionDigits: mm < 1000 ? 1 : 0 })} cm`;
  const joints = $derived({
    x: Array.from({ length: Math.min(g.cols, 400) - 1 }, (_, i) => (g.margin + (i + 1) * g.cell.w) * k),
    y: Array.from({ length: Math.min(g.rows, 400) - 1 }, (_, i) => (g.margin + (i + 1) * g.cell.h) * k),
  });
  /** Čísla stránek jen tam, kde se vejdou. */
  const numbers = $derived(
    mode === "tiled" && !bare && g.cols * g.rows > 1 && g.cell.w * k > 30 && g.cell.h * k > 24
      ? Array.from({ length: g.cols * g.rows }, (_, i) => ({
          n: i + 1,
          x: (g.margin + (i % g.cols) * g.cell.w) * k + 5,
          y: (g.margin + (Math.floor(i / g.cols) + 1) * g.cell.h) * k - 6,
        }))
      : [],
  );
</script>

<div class="preview" bind:clientWidth={boxW} bind:clientHeight={boxH} data-print-preview={failed ? "failed" : image ? "ready" : "loading"}>
  {#if k > 0}
    <svg width={boxW} height={boxH} role="img" aria-label={tx().label}>
      <g transform="translate({x0} {y0})">
        <rect class="paper" width={area.w * k} height={area.h * k} />
        {#if image}
          <image
            href={image}
            x={(g.content.x - area.x) * k}
            y={(g.content.y - area.y) * k}
            width={g.content.w * k}
            height={g.content.h * k}
          />
        {/if}
        {#if mode === "tiled" && !bare}
          {#each joints.x as x, i (i)}<line class="joint" x1={x} x2={x} y1="0" y2={area.h * k} />{/each}
          {#each joints.y as y, i (i)}<line class="joint" y1={y} y2={y} x1="0" x2={area.w * k} />{/each}
          {#each numbers as p (p.n)}<text class="page" x={p.x} y={p.y}>{p.n}</text>{/each}
        {/if}
        {#if sized}
          <text class="size" x={(area.w * k) / 2} y="-8" text-anchor="middle">{cm(g.width)}</text>
          <text class="size" transform="translate(-8 {(area.h * k) / 2}) rotate(-90)" text-anchor="middle">{cm(g.height)}</text>
        {/if}
        {#if compare}
          <g transform="translate({area.w * k + GAP} {(area.h - A4.h) * k})">
            <rect class="a4" width={A4.w * k} height={A4.h * k} />
            <text class="size" x={(A4.w * k) / 2} y={-5} text-anchor="middle">A4</text>
          </g>
        {/if}
      </g>
    </svg>
  {/if}
  {#if failed}<p>{tx().failed}</p>{:else if !image}<p role="status">{tx().loading}</p>{/if}
</div>

<style>
  .preview {
    position: relative; height: 100%; min-height: 0; overflow: hidden;
    background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius);
  }
  svg { position: absolute; inset: 0; display: block; }
  /* papír je bílý i v tmavém vzhledu */
  .paper { fill: #ffffff; stroke: var(--border-strong); }
  .joint { stroke: #c0392b; stroke-width: 1; stroke-dasharray: 5 4; opacity: 0.75; }
  .page { fill: #a33226; font-size: 12px; font-weight: 600; }
  .size { fill: var(--muted); font-size: 12px; }
  .a4 { fill: none; stroke: var(--muted); stroke-dasharray: 3 3; }
  p { position: absolute; inset: 0; margin: auto; height: fit-content; padding: 0 1rem; text-align: center; color: #5f6670; }
</style>
