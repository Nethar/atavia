<script lang="ts" module>
  /** Jiný obsah než strom (např. vějířový graf): rozměry bez okrajů a nadpisu a SVG k tisku. */
  export interface PrintSource {
    width: number;
    height: number;
    svg: (opt: { title: string }) => string;
  }
</script>

<script lang="ts">
  import { t } from "$lib/i18n";
  // Tisk a export stromu: PDF na jednu stránku, na více stránek k slepení
  // nebo jako plakát; obrázek PNG nebo vektorové SVG.
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "@tauri-apps/plugin-dialog";
  import Modal from "./Modal.svelte";
  import type { Layout } from "./treeLayout";
  import { treeSvg } from "./treeSvg";

  let {
    layout,
    source,
    defaultTitle,
    onclose,
  }: { layout?: Layout; source?: PrintSource; defaultTitle: string; onclose: () => void } = $props();
  const size = $derived<{ width: number; height: number }>(source ?? layout!);

  type Paper = "A4" | "A3" | "A5" | "Letter";
  type Orientation = "auto" | "portrait" | "landscape";
  type Mode = "fit" | "tiled" | "poster";

  // nastavení si okno pamatuje mezi otevřeními
  const saved = JSON.parse(localStorage.getItem("print") ?? "{}");
  let mode = $state<Mode>(saved.mode ?? "fit");
  let paper = $state<Paper>(saved.paper ?? "A4");
  let orientation = $state<Orientation>(saved.orientation ?? "auto");
  let scalePct = $state<number>(saved.scalePct ?? 60);
  let margin = $state<number>(saved.margin ?? 10);
  // ručně napsaný okraj mimo rozsah pole nebo prázdné pole (null)
  const marginMm = $derived(Math.min(50, Math.max(0, Number(margin) || 0)));
  let portraits = $state<boolean>(saved.portraits ?? true);
  // rozlišení obrázku PNG; strom na obrazovce má 96 bodů na palec
  const DPIS = [150, 300, 600];
  let dpi = $state<number>(DPIS.includes(saved.dpi) ? saved.dpi : 300);
  // nadpis se předvyplní jen při otevření okna
  // svelte-ignore state_referenced_locally
  let title = $state(defaultTitle);
  let busy = $state(false);
  let error = $state("");

  $effect(() => {
    localStorage.setItem("print", JSON.stringify({ mode, paper, orientation, scalePct, margin, portraits, dpi }));
  });

  const PAPER_MM: Record<Paper, [number, number]> = {
    A4: [210, 297],
    A3: [297, 420],
    A5: [148, 210],
    Letter: [215.9, 279.4],
  };
  const PT_PER_MM = 72 / 25.4;
  const PT_PER_PX = 0.75;

  /** Odhad počtu stránek; počítá stejně jako jádro. */
  const pages = $derived.by(() => {
    if (mode !== "tiled") return null;
    const scale = Math.max(5, scalePct) / 100;
    const titleH = title.trim() ? 40 : 0;
    const w = (size.width + 48) * PT_PER_PX * scale;
    const h = (size.height + 48 + titleH) * PT_PER_PX * scale;
    let [pw, ph] = PAPER_MM[paper].map((v) => v * PT_PER_MM);
    const landscape = orientation === "auto" ? w > h : orientation === "landscape";
    if (landscape) [pw, ph] = [ph, pw];
    const aw = pw - 2 * marginMm * PT_PER_MM;
    const ah = ph - 2 * marginMm * PT_PER_MM - 14;
    const n = (c: number, a: number) => Math.max(1, Math.ceil((c - 0.5) / a));
    return [n(w, aw), n(h, ah)];
  });

  const posterSize = $derived.by(() => {
    if (mode !== "poster") return null;
    const scale = Math.max(5, scalePct) / 100;
    const mm = (px: number) => Math.round((px * PT_PER_PX * scale) / PT_PER_MM + 2 * marginMm);
    return [mm(size.width + 48), mm(size.height + 48 + (title.trim() ? 40 : 0))];
  });

  /** Rozměry obrázku PNG v bodech; jádro větší obrázek zmenší na 16 384 bodů na delší straně. */
  const MAX_PNG_SIDE = 16384;
  const pngPixels = $derived.by(() => {
    const w = size.width + 48;
    const h = size.height + 48 + (title.trim() ? 40 : 0);
    const scale = Math.min(dpi / 96, MAX_PNG_SIDE / Math.max(w, h));
    return { w: Math.ceil(w * scale), h: Math.ceil(h * scale), reduced: dpi / 96 > MAX_PNG_SIDE / Math.max(w, h) };
  });

  function options() {
    const scale = Math.max(5, scalePct) / 100;
    return {
      paper,
      orientation,
      layout: mode === "fit" ? "fit" : mode === "tiled" ? { tiled: { scale } } : { poster: { scale } },
      margin_mm: marginMm,
      title: title.trim(),
    };
  }

  function svg(forFile = false) {
    // do souboru SVG portréty nejdou (jsou uložené v rodokmenu)
    if (source) return source.svg({ title: title.trim() });
    return treeSvg(layout!, { title: title.trim(), portraits: portraits && !forFile });
  }

  async function run(action: () => Promise<void>) {
    busy = true;
    error = "";
    try {
      await action();
    } catch (e) {
      error = typeof e === "object" && e && "message" in e ? String((e as { message: string }).message) : String(e);
    } finally {
      busy = false;
    }
  }

  function safeName() {
    return (title.trim() || t().tree.defaultFile).replace(/[\\/:*?"<>|]/g, "_");
  }

  const print = () =>
    run(async () => {
      await invoke("print_svg", { svg: svg(), options: options() });
    });

  const exportAs = (format: "pdf" | "png" | "svg") =>
    run(async () => {
      const names = { pdf: t().tree.pdfFilter, png: t().tree.pngFilter, svg: t().tree.svgFilter };
      const path = await save({
        defaultPath: `${safeName()}.${format}`,
        filters: [{ name: names[format], extensions: [format] }],
      });
      if (!path) return;
      await invoke("export_svg", {
        svg: svg(format === "svg"),
        format,
        options: options(),
        pngScale: dpi / 96,
        path,
      });
      onclose();
    });
</script>

<Modal title={t().tree.printTitle} {onclose}>
  <div class="form">
    <label class="row">{t().tree.heading} <input bind:value={title} placeholder={t().tree.noHeading} /></label>

    <fieldset>
      <legend>{t().tree.layout}</legend>
      <label><input type="radio" bind:group={mode} value="fit" /> {t().tree.onePage}</label>
      <label><input type="radio" bind:group={mode} value="tiled" /> {t().tree.tiled}</label>
      <label><input type="radio" bind:group={mode} value="poster" /> {t().tree.poster}</label>
    </fieldset>

    <div class="grid">
      {#if mode !== "poster"}
        <label>{t().tree.paper}
          <select bind:value={paper}>
            <option value="A4">A4</option>
            <option value="A3">A3</option>
            <option value="A5">A5</option>
            <option value="Letter">Letter</option>
          </select>
        </label>
        <label>{t().tree.paperOrientation}
          <select bind:value={orientation}>
            <option value="auto">{t().tree.byTree}</option>
            <option value="portrait">{t().tree.portrait}</option>
            <option value="landscape">{t().tree.landscape}</option>
          </select>
        </label>
      {/if}
      {#if mode !== "fit"}
        <label>{t().tree.size} <span class="num"><input type="number" min="5" max="400" step="5" bind:value={scalePct} /> %</span></label>
      {/if}
      <label>{t().tree.margin} <span class="num"><input type="number" min="0" max="50" bind:value={margin} /> mm</span></label>
    </div>

    {#if !source}
      <label class="check"><input type="checkbox" bind:checked={portraits} /> {t().tree.portraits}</label>
    {/if}

    <label class="row-inline">{t().tree.pngDpi}
      <select bind:value={dpi}>
        {#each DPIS as d (d)}<option value={d}>{d} DPI</option>{/each}
      </select>
    </label>
    {#if pngPixels.reduced}
      <p class="note warn">{t().tree.pngReduced(pngPixels.w, pngPixels.h)}</p>
    {:else if dpi >= 600}
      <p class="note warn">{t().tree.pngLarge(pngPixels.w, pngPixels.h)}</p>
    {/if}

    {#if pages}
      <p class="note">{t().tree.pages(pages[0] * pages[1], pages[0], pages[1])}</p>
    {:else if posterSize}
      <p class="note">{t().tree.posterSize(posterSize[0], posterSize[1])}</p>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>

  {#snippet footer()}
    <button onclick={() => exportAs("png")} disabled={busy}>{t().tree.png}</button>
    <button onclick={() => exportAs("svg")} disabled={busy}>{t().tree.svg}</button>
    <button onclick={() => exportAs("pdf")} disabled={busy}>{t().tree.pdf}</button>
    <button class="primary" onclick={print} disabled={busy}>{busy ? t().tree.preparing : t().tree.print}</button>
  {/snippet}
</Modal>

<style>
  .form { display: flex; flex-direction: column; gap: 0.8rem; }
  label { display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.85rem; color: var(--muted); }
  label.row input { font-size: 1rem; }
  fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.5rem 0.75rem; display: flex; flex-direction: column; gap: 0.35rem; }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  fieldset label, label.check { flex-direction: row; align-items: center; gap: 0.5rem; color: inherit; font-size: 0.95rem; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(9rem, 1fr)); gap: 0.6rem; }
  .num { display: inline-flex; align-items: center; gap: 0.3rem; color: inherit; }
  .num input { width: 4.5rem; }
  .note { margin: 0; font-size: 0.85rem; color: var(--muted); }
  .error { margin: 0; color: var(--danger); }
  label.row-inline { flex-direction: row; align-items: center; gap: 0.5rem; color: inherit; font-size: 0.95rem; }
  .warn { color: var(--warn-ink); }
</style>
