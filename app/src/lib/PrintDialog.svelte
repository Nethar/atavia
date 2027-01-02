<script lang="ts" module>
  /** Jiný obsah než strom (např. vějířový graf): rozměry bez okrajů a nadpisu a SVG k tisku. */
  export interface PrintSource {
    width: number;
    height: number;
    svg: (opt: { title: string }) => string;
    /** Nadpis okna, když nejde o strom. */
    windowTitle?: string;
    /** Název souboru, když je nadpis prázdný. */
    fileName?: string;
    /** Velikost písma údajů v bodech obrazovky; bez ní se velikost písma na papíře neuvádí. */
    textPx?: number;
  }
</script>

<script lang="ts">
  import { locale, t } from "$lib/i18n";
  // Tisk a export stromu. Nahoře se zvolí, co má vzniknout (tisk, PDF, obrázek), pod tím jsou
  // jen volby, které k tomu patří: u papíru jedna stránka, více stránek k slepení nebo plakát,
  // u obrázku PNG s rozlišením, nebo vektorové SVG.
  import { onDestroy, untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { save } from "$lib/fileDialog";
  import { shortcut } from "$lib/keys";
  import Modal from "./Modal.svelte";
  import { previewScale, printGeometry, textPt, type Paper, type PaperOrientation, type PrintMode } from "./features/print-preview/geometry";
  import PrintPreview from "./features/print-preview/PrintPreview.svelte";
  import { tx } from "./features/print-preview/texts";
  import type { Layout } from "./treeLayout";
  import { printedSize } from "./features/evidence/svg";
  import { treeSvg } from "./treeSvg";

  let {
    layout,
    source,
    defaultTitle,
    onclose,
  }: { layout?: Layout; source?: PrintSource; defaultTitle: string; onclose: () => void } = $props();
  const size = $derived<{ width: number; height: number }>(source ?? printedSize(layout!));

  // nastavení si okno pamatuje mezi otevřeními
  const saved = JSON.parse(localStorage.getItem("print") ?? "{}");
  let mode = $state<PrintMode>(saved.mode ?? "fit");
  let paper = $state<Paper>(saved.paper ?? "A4");
  let orientation = $state<PaperOrientation>(saved.orientation ?? "auto");
  let scalePct = $state<number>(saved.scalePct ?? 60);
  let margin = $state<number>(saved.margin ?? 10);
  // ručně napsaný okraj mimo rozsah pole nebo prázdné pole (null)
  const marginMm = $derived(Math.min(50, Math.max(0, Number(margin) || 0)));
  /** Okno se otevírá vždy na tisku, ostatní volby si pamatuje. */
  let target = $state<"print" | "pdf" | "image">("print");
  let format = $state<"png" | "svg">(saved.format === "svg" ? "svg" : "png");
  let imagePct = $state<number>(saved.imagePct ?? 100);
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
    localStorage.setItem("print", JSON.stringify({ mode, paper, orientation, scalePct, margin, portraits, dpi, format, imagePct }));
  });

  /** Rozměr SVG v bodech obrazovky: strom s okrajem 24 bodů a nadpisem. */
  const content = $derived({ w: Math.ceil(size.width + 48), h: Math.ceil(size.height + 48 + (title.trim() ? 40 : 0)) });
  const geometry = $derived(
    printGeometry(content.w, content.h, { mode, paper, orientation, margin: marginMm, scale: Math.max(5, scalePct) / 100 }),
  );

  /** Rozměry obrázku PNG v bodech; jádro větší obrázek zmenší na 32 768 bodů na delší straně
   *  (MAX_PNG_SIDE v render.rs). Obrázek má vlastní velikost v procentech. */
  const MAX_PNG_SIDE = 32768;
  const pngSize = $derived(Math.min(400, Math.max(5, Number(imagePct) || 100)) / 100);
  const pngPixels = $derived.by(() => {
    const { w, h } = content;
    const wanted = (pngSize * dpi) / 96;
    const scale = Math.min(wanted, MAX_PNG_SIDE / Math.max(w, h));
    return {
      w: Math.ceil(w * scale),
      h: Math.ceil(h * scale),
      reduced: wanted > scale,
      // skutečné rozlišení zmenšeného obrázku
      dpi: Math.round((dpi * scale) / wanted),
    };
  });

  /** Písmo údajů v boxu (12 bodů obrazovky) pod touto velikostí v pt už se nedá přečíst. */
  const MIN_READABLE_PT = 5;
  const TEXT_PX = 12;
  const paperText = $derived(textPt(source?.textPx ?? TEXT_PX, geometry.scale));
  const tooSmall = $derived(mode === "fit" && paperText < MIN_READABLE_PT);
  const number = (n: number, digits: number) => n.toLocaleString(locale(), { maximumFractionDigits: digits });
  const cm = (mm: number) => number(mm / 10, mm < 1000 ? 1 : 0);

  // ---- náhled ----
  let image = $state<string | null>(null);
  let imageFailed = $state(false);
  let drawing: Promise<void> = Promise.resolve();
  let request = 0;
  function show(url: string | null) {
    if (image) URL.revokeObjectURL(image);
    image = url;
  }
  /** Obrázek stromu kreslí jádro týmž kódem jako PDF a PNG, náhled proto přesně odpovídá tisku. */
  async function draw(mine: number) {
    if (mine !== request) return;
    try {
      const data = await invoke<ArrayBuffer>("svg_png", { svg: svg(), scale: previewScale(content.w, content.h, devicePixelRatio) });
      if (mine !== request) return;
      show(URL.createObjectURL(new Blob([data], { type: "image/png" })));
      imageFailed = false;
    } catch (e) {
      console.error("Náhled tisku", e);
      if (mine === request) imageFailed = true;
    }
  }
  // papír, okraj ani velikost obrázek nemění, kreslí se znovu jen kvůli nadpisu, portrétům a stromu
  $effect(() => {
    void [title, portraits, layout, source];
    const mine = ++request;
    // první náhled hned, jak se ukáže okno; při psaní nadpisu až po chvilce klidu
    const timer = setTimeout(() => (drawing = drawing.then(() => draw(mine))), untrack(() => image) ? 350 : 30);
    return () => clearTimeout(timer);
  });
  onDestroy(() => {
    request++;
    show(null);
  });

  function switchMode(to: PrintMode) {
    mode = to;
    // na plakátu i na více stránkách ať je písmo aspoň 60 % velikosti na obrazovce
    if (scalePct < 60) scalePct = 60;
  }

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
    return (title.trim() || source?.fileName || t().tree.defaultFile).replace(/[\\/:*?"<>|]/g, "_");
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
        pngScale: (pngSize * dpi) / 96,
        pngDpi: dpi,
        path,
      });
      onclose();
    });
</script>

<Modal title={source?.windowTitle ?? t().tree.printTitle} {onclose} huge>
  <div class="split">
  <div class="form">
    <div class="seg" role="radiogroup" aria-label={tx().target}>
      <!-- Ctrl/⌘ P u PDF a obrázku přepne na tisk, podruhé vytiskne (viz printKey v +page.svelte) -->
      <label class:on={target === "print"}><input type="radio" name="print-target" value="print" bind:group={target} data-print-key={target === "print" ? undefined : ""} />{tx().toPrint}</label>
      <label class:on={target === "pdf"}><input type="radio" name="print-target" value="pdf" bind:group={target} />{tx().toPdf}</label>
      <label class:on={target === "image"}><input type="radio" name="print-target" value="image" bind:group={target} />{tx().toImage}</label>
    </div>
    <label class="row">{t().tree.heading} <input bind:value={title} placeholder={t().tree.noHeading} /></label>

    {#if target === "image"}
      <fieldset data-image-options>
        <legend>{tx().imageType}</legend>
        <label><input type="radio" bind:group={format} value="png" /> {tx().png}</label>
        <label><input type="radio" bind:group={format} value="svg" /> {tx().svg}</label>
      </fieldset>
      {#if format === "png"}
        <div class="grid">
          <label>{tx().dpi}
            <select bind:value={dpi}>
              {#each DPIS as d (d)}<option value={d}>{d} DPI</option>{/each}
            </select>
          </label>
          <label>{t().tree.size} <span class="num"><input type="number" min="5" max="400" step="5" bind:value={imagePct} /> %</span></label>
        </div>
      {/if}
    {:else}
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
    {/if}

    {#if !source}
      {#if target === "image" && format === "svg"}
        <p class="note">{tx().svgPortraits}</p>
      {:else}
        <label class="check"><input type="checkbox" bind:checked={portraits} /> {t().tree.portraits}</label>
      {/if}
    {/if}

    {#if target === "image" && format === "png"}
      {#if pngPixels.reduced}
        <p class="note warn alert" data-png-reduced>{t().tree.pngReduced(pngPixels.dpi)}</p>
      {:else}
        <p class="note">{t().tree.pngHint}</p>
      {/if}
    {:else if target !== "image" && tooSmall}
      <div class="note warn alert" data-small-text>
        <p>{t().tree.tooSmallText(number(paperText, 1), paper)}</p>
        <div class="switch">
          <button type="button" onclick={() => switchMode("poster")}>{t().tree.switchPoster}</button>
          <button type="button" onclick={() => switchMode("tiled")}>{t().tree.switchTiled}</button>
        </div>
      </div>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
  </div>
  <div class="paper">
    <div class="sheet"><PrintPreview {geometry} {mode} {image} failed={imageFailed} bare={target === "image"} /></div>
    {#if target === "image"}
      {#if format === "png"}
        <p class="note" data-png-size>
          {t().tree.pngResult(pngPixels.w.toLocaleString(locale()), pngPixels.h.toLocaleString(locale()))}{#if !pngPixels.reduced && dpi >= 600}. {t().tree.pngLarge}{:else}.{/if}
        </p>
      {/if}
    {:else}
      <p class="note" data-print-size>
        {#if mode === "tiled"}
          {t().tree.pages(geometry.cols * geometry.rows, geometry.cols, geometry.rows)}
          {#if geometry.cols * geometry.rows > 1}{" "}{tx().glued(cm(geometry.width), cm(geometry.height))}{/if}
        {:else if mode === "poster"}
          {t().tree.posterSize(Math.round(geometry.width), Math.round(geometry.height))}
        {:else}
          {paper} {geometry.landscape ? t().tree.landscape : t().tree.portrait}.
        {/if}
        {#if marginMm > 0}{" "}{geometry.cols * geometry.rows > 1 ? tx().marginCut : tx().marginEmpty}{/if}
        {#if !source || source.textPx}{" "}{tx().text(number(paperText, 1))}{/if}
      </p>
    {/if}
  </div>
  </div>

  {#snippet footer()}
    {#if target === "print"}
      <button class="primary" onclick={print} disabled={busy} title={shortcut("Mod+P")} data-print-key>{busy ? t().tree.preparing : t().tree.print}</button>
    {:else if target === "pdf"}
      <button class="primary" onclick={() => exportAs("pdf")} disabled={busy}>{busy ? t().tree.preparing : t().tree.pdf}</button>
    {:else}
      <button class="primary" onclick={() => exportAs(format)} disabled={busy}>{busy ? t().tree.preparing : tx().saveImage}</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .split { display: grid; grid-template-columns: 19rem minmax(0, 1fr); gap: 1.1rem; height: min(36rem, calc(90vh - 10rem)); }
  .split > .form { overflow-y: auto; min-height: 0; padding-right: 0.2rem; }
  .paper { display: flex; flex-direction: column; gap: 0.5rem; min-height: 0; }
  .sheet { flex: 1; min-height: 0; }
  .seg { display: flex; flex: none; border: 1px solid var(--border); border-radius: 0.5rem; overflow: hidden; }
  .seg label { flex: 1; display: block; padding: 0.45rem 0.4rem; text-align: center; color: inherit; font-size: 0.95rem; cursor: pointer; }
  .seg label + label { border-left: 1px solid var(--border); }
  .seg label.on { background: var(--accent); color: var(--accent-ink); font-weight: 600; }
  /* přepínač ovládá klávesnice dál, jen se nekreslí kolečko */
  .seg input { position: absolute; opacity: 0; width: 1px; height: 1px; }
  .seg label:focus-within { outline: 2px solid var(--accent); outline-offset: -4px; }
  /* úzké okno: náhled nahoře, volby pod ním */
  @media (max-width: 46rem) {
    .split { display: flex; flex-direction: column-reverse; justify-content: flex-end; height: auto; }
    .split > .form { overflow: visible; }
    .sheet { flex: none; height: 40vh; }
  }
  .form { display: flex; flex-direction: column; gap: 0.8rem; }
  label { display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.85rem; color: var(--muted); }
  fieldset { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.5rem 0.75rem; display: flex; flex-direction: column; gap: 0.35rem; }
  legend { font-size: 0.85rem; color: var(--muted); padding: 0 0.3rem; }
  fieldset label, label.check { flex-direction: row; align-items: center; gap: 0.5rem; color: inherit; font-size: 0.95rem; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(9rem, 1fr)); gap: 0.6rem; }
  .num { display: inline-flex; align-items: center; gap: 0.3rem; color: inherit; }
  .num input { width: 4.5rem; }
  .note { margin: 0; font-size: 0.85rem; color: var(--muted); }
  /* výrazné upozornění: nečitelné písmo, zmenšený obrázek */
  .note.alert {
    padding: 0.5rem 0.7rem; border: 1px solid var(--warn-border); border-radius: var(--radius-chip);
    background: var(--warn-bg); color: var(--warn-ink);
  }
  .note.alert p { margin: 0; }
  .switch { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: 0.5rem; }
  .error { margin: 0; color: var(--danger); }
  .warn { color: var(--warn-ink); }
</style>
