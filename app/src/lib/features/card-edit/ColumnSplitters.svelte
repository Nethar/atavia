<script lang="ts">
  // Posuvné čáry v mezerách mezi sloupci karty osoby. Počet sloupců určuje styl karty
  // (nastavení a šířka okna); tady se jen přečte a podle uložených podílů se kartě
  // nastaví proměnné --col-1 … --col-3. V jednom sloupci, nebo když se na kartu nevejdou
  // nejmenší šířky sloupců, čáry nejsou a platí výchozí šířky ze stylu.
  import Splitter from "$lib/features/person-fields/Splitter.svelte";
  import { cardColumnShares, cardLayout, setCardColumnShares, type ColumnCount } from "./prefs.svelte";
  import { tx } from "./texts";

  /** Nejmenší šířka sloupce v rem (políčka jména a data zůstanou čitelná). */
  const MIN_REM = 20;
  /** Výchozí podíly, stejné jako ve stylu karty (PersonCardView). */
  const DEFAULTS: Record<ColumnCount, number[]> = { 2: [1.15 / 2.15, 1 / 2.15], 3: [1 / 3, 1 / 3, 1 / 3] };

  let anchor = $state<HTMLElement>();
  let count = $state<ColumnCount | 0>(0);
  /** Šířka všech sloupců dohromady bez mezer (px). */
  let available = $state(0);
  let min = $state(320);

  function measure(card: HTMLElement) {
    const style = getComputedStyle(card);
    const tracks = style.display === "grid" ? style.gridTemplateColumns.split(" ").length : 0;
    const columns: ColumnCount | 0 = tracks === 2 || tracks === 3 ? tracks : 0;
    const width = card.clientWidth - (parseFloat(style.columnGap) || 0) * (tracks - 1);
    min = MIN_REM * parseFloat(getComputedStyle(document.documentElement).fontSize);
    available = width;
    count = columns && width * Math.min(...DEFAULTS[columns]) >= min ? columns : 0;
  }

  $effect(() => {
    const card = anchor?.parentElement;
    if (!card) return;
    void cardLayout(); // jiné rozložení změní sloupce i bez změny velikosti
    measure(card);
    // až v dalším snímku: změna sloupců změní výšku karty a pozorovatel by hlásil smyčku
    let frame = 0;
    const observer = new ResizeObserver(() => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => measure(card));
    });
    observer.observe(card);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
    };
  });

  /** Skutečné šířky sloupců (px): uložené podíly omezené nejmenší šířkou. */
  const widths = $derived.by(() => {
    if (!count) return [];
    const shares = cardColumnShares(count) ?? DEFAULTS[count];
    const result: number[] = [];
    let rest = available;
    for (let i = 0; i < count - 1; i++) {
      const width = Math.min(Math.max(shares[i] * available, min), rest - min * (count - 1 - i));
      result.push(width);
      rest -= width;
    }
    return [...result, rest];
  });

  $effect(() => {
    const card = anchor?.parentElement;
    if (!card) return;
    const custom = count && cardColumnShares(count);
    for (let i = 0; i < 3; i++) {
      if (custom && i < count) card.style.setProperty(`--col-${i + 1}`, `${widths[i]}fr`);
      else card.style.removeProperty(`--col-${i + 1}`);
    }
    // místo hlášky „Uloženo“ v prvním ze tří sloupců
    if (custom && count === 3) card.style.setProperty("--col-2-share", String(widths[1] / (widths[0] + widths[1])));
    else card.style.removeProperty("--col-2-share");
  });

  /** Čára `i` mění jen dva sloupce vedle sebe, třetí zůstane, jak je. */
  function resize(i: number, width: number) {
    if (!count) return;
    const next = [...widths];
    next[i + 1] += next[i] - width;
    next[i] = width;
    setCardColumnShares(count, next.map((w) => w / available));
  }
</script>

<span class="anchor" bind:this={anchor}></span>
{#each widths.slice(0, -1) as width, i (i)}
  <div class="gap" style:grid-column={i + 1} data-card-splitter={i + 1}>
    <Splitter
      bind:width={() => Math.round(width), (w) => resize(i, w)}
      {min}
      max={Math.floor(width + widths[i + 1] - min)}
      initial={0}
      onreset={() => count && setCardColumnShares(count, null)}
      label={tx().columnsWidth}
    />
  </div>
{/each}

<style>
  .anchor { display: none; }
  /* nulová šířka uprostřed mezery mezi sloupci, výška podle nejdelšího sloupce */
  .gap { grid-row: 2; justify-self: end; align-self: stretch; width: 0; margin-right: -0.5rem; display: flex; }
</style>
