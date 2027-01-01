<script lang="ts">
  // Náhled papíru v okně Tisk a export: strom tak, jak vyjde na jednom listu, na listech
  // k slepení (jednotlivé listy s okraji a čísly), nebo na plakátu vedle listu A4. Okraj je šedý.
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
    /** Jen obrázek stromu bez papíru (ukládá se obrázek). */
    bare?: boolean;
  } = $props();

  let boxW = $state(0);
  let boxH = $state(0);

  const A4 = { w: 210, h: 297 };
  /** Mezera mezi plakátem a listem A4 pro srovnání (body obrazovky). */
  const GAP = 10;
  /** Mezera mezi listy, které se budou lepit. */
  const SHEET_GAP = 6;
  /** Víc listů by v náhledu bylo jen čarami; kreslí se pak slepené. */
  const MAX_SHEETS = 150;
  /** Místo pro popisky rozměrů nahoře a vlevo. */
  const LABEL = 22;
  const EDGE = 8;

  const count = $derived(g.cols * g.rows);
  const sheets = $derived(!bare && mode === "tiled" && count > 1 && count <= MAX_SHEETS);
  const glued = $derived(!bare && mode === "tiled" && count > MAX_SHEETS);
  const sized = $derived(!bare && (mode === "poster" || glued));
  /** U velkého plakátu list A4 vedle, aby bylo poznat, jak je velký. */
  const compare = $derived(!bare && mode === "poster" && g.width * g.height > 2.5 * A4.w * A4.h);
  /** Kreslená plocha v milimetrech a mezery v bodech obrazovky. */
  const area = $derived(
    bare ? { x: g.content.x, y: g.content.y, w: g.content.w, h: g.content.h }
    : sheets ? { x: 0, y: 0, w: g.cols * g.sheet.w, h: g.rows * g.sheet.h }
    : { x: 0, y: 0, w: g.width, h: g.height },
  );
  const gaps = $derived(sheets ? { w: (g.cols - 1) * SHEET_GAP, h: (g.rows - 1) * SHEET_GAP } : { w: compare ? GAP : 0, h: 0 });
  const k = $derived.by(() => {
    const pad = sized ? LABEL : EDGE;
    const w = boxW - pad - EDGE - gaps.w;
    const h = boxH - pad - EDGE - gaps.h;
    return Math.max(0, Math.min(w / (area.w + (compare ? A4.w : 0)), h / Math.max(area.h, compare ? A4.h : 0)));
  });
  const totalW = $derived(area.w * k + gaps.w + (compare ? A4.w * k : 0));
  const x0 = $derived((boxW - totalW + (sized ? LABEL - EDGE : 0)) / 2);
  const y0 = $derived((boxH - area.h * k - gaps.h + (sized ? LABEL - EDGE : 0)) / 2);

  const cm = (mm: number) => `${(mm / 10).toLocaleString(locale(), { maximumFractionDigits: mm < 1000 ? 1 : 0 })} cm`;
  /** Listy tak, jak vyjdou z tiskárny: poloha listu a která část stromu na něm je. */
  const pages = $derived(
    Array.from({ length: bare ? 0 : sheets ? count : 1 }, (_, i) => {
      const [col, row] = [i % g.cols, Math.floor(i / g.cols)];
      return {
        n: i + 1,
        x: sheets ? col * (g.sheet.w * k + SHEET_GAP) : 0,
        y: sheets ? row * (g.sheet.h * k + SHEET_GAP) : 0,
        left: g.content.x - g.margin - (sheets ? col * g.cell.w : 0),
        top: g.content.y - g.margin - (sheets ? row * g.cell.h : 0),
      };
    }),
  );
  const sheet = $derived(sheets || !glued ? (bare ? g.content : g.sheet) : { w: g.width, h: g.height });
  const inner = $derived(glued ? { w: g.width - 2 * g.margin, h: g.height - 2 * g.margin } : mode === "tiled" ? g.cell : { w: g.sheet.w - 2 * g.margin, h: g.sheet.h - 2 * g.margin });
  const joints = $derived({
    x: Array.from({ length: glued ? Math.min(g.cols, 400) - 1 : 0 }, (_, i) => (g.margin + (i + 1) * g.cell.w) * k),
    y: Array.from({ length: glued ? Math.min(g.rows, 400) - 1 : 0 }, (_, i) => (g.margin + (i + 1) * g.cell.h) * k),
  });
  /** Čísla stránek jen tam, kde se vejdou. */
  const numbered = $derived(sheets && g.cell.w * k > 30 && g.cell.h * k > 24);
</script>

<div class="preview" bind:clientWidth={boxW} bind:clientHeight={boxH} data-print-preview={failed ? "failed" : image ? "ready" : "loading"}>
  {#if k > 0}
    <svg width={boxW} height={boxH} role="img" aria-label={tx().label}>
      <g transform="translate({x0} {y0})">
        {#if bare}
          <rect class="paper" width={area.w * k} height={area.h * k} />
          {#if image}<image href={image} width={area.w * k} height={area.h * k} />{/if}
        {/if}
        {#each pages as p (p.n)}
          <g transform="translate({p.x} {p.y})">
            <rect class="paper margin" width={sheet.w * k} height={sheet.h * k} />
            <rect class="inner" x={g.margin * k} y={g.margin * k} width={inner.w * k} height={inner.h * k} />
            {#if image}
              <svg x={g.margin * k} y={g.margin * k} width={inner.w * k} height={inner.h * k}>
                <image href={image} x={p.left * k} y={p.top * k} width={g.content.w * k} height={g.content.h * k} />
              </svg>
            {/if}
            {#if numbered}<text class="page" x={g.margin * k + 5} y={(g.margin + g.cell.h) * k - 6}>{p.n}</text>{/if}
          </g>
        {/each}
        {#each joints.x as x, i (i)}<line class="joint" x1={x} x2={x} y1="0" y2={area.h * k} />{/each}
        {#each joints.y as y, i (i)}<line class="joint" y1={y} y2={y} x1="0" x2={area.w * k} />{/each}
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
  .preview > svg { position: absolute; inset: 0; display: block; }
  /* papír je bílý i v tmavém vzhledu */
  .paper { fill: #ffffff; stroke: var(--border-strong); }
  .margin { fill: #dfe5ee; }
  .inner { fill: #ffffff; }
  .joint { stroke: #c0392b; stroke-width: 1; stroke-dasharray: 5 4; opacity: 0.75; }
  .page { fill: #a33226; font-size: 12px; font-weight: 600; }
  .size { fill: var(--muted); font-size: 12px; }
  .a4 { fill: none; stroke: var(--muted); stroke-dasharray: 3 3; }
  p { position: absolute; inset: 0; margin: auto; height: fit-content; padding: 0 1rem; text-align: center; color: #5f6670; }
</style>
