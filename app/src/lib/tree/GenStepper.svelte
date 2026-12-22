<script lang="ts">
  // Počet generací na liště stromu: ▲ (předci) nebo ▼ (potomci), −, „4 z 11“ a +.
  // Klik na číslo ukáže všechny zapsané generace, další klik vrátí původní počet.
  import { t } from "$lib/i18n";
  import { ALL_GENERATIONS, generationRange } from "./generations";

  let {
    value = $bindable(),
    total,
    min = 1,
    blanks = 0,
    arrow,
    title,
    fewer,
    more,
  }: {
    value: number;
    /** Kolik generací je zapsaných (null, dokud se nenačte). */
    total: number | null;
    min?: number;
    /** Do které generace jdou prázdná místa pro neznámé předky (0 = žádná). */
    blanks?: number;
    arrow: "▲" | "▼";
    title: string;
    fewer: string;
    more: string;
  } = $props();

  const range = $derived(generationRange(value, total, min, blanks));
  const n = $derived(range.shown);
  const text = $derived(total === null || n > total ? String(n) : t().tree.genOfTotal(n, total));
  /** Nejdelší text počítadla, aby se tlačítka při klikání neposouvala. */
  const widest = $derived(total === null ? "00" : t().tree.genOfTotal(total, total));

  /** Počet před „všechny generace“, ke kterému se další klik vrátí. */
  let back = $state(4);
  $effect(() => {
    if (value < ALL_GENERATIONS) back = value;
  });
  const all = $derived(value >= ALL_GENERATIONS);
  const hint = $derived(all ? t().tree.genBack : t().tree.genAll);
  const idle = $derived(total === null || (all ? generationRange(back, total, min, blanks).shown === n : n === total));
</script>

<span class="stepper" {title}>
  <span class="arrow" aria-hidden="true">{arrow}</span>
  <button onclick={() => (value = Math.max(min, n - 1))} disabled={n <= min} aria-label={fewer}>−</button>
  <button class="count" onclick={() => (value = all ? back : ALL_GENERATIONS)} disabled={idle} title={idle ? title : hint} aria-label={`${title}: ${text}`} data-shown={n} data-total={total}>
    <span class="widest" aria-hidden="true">{widest}</span><span>{text}</span>
  </button>
  <button onclick={() => (value = Math.min(range.max, n + 1))} disabled={n >= range.max} aria-label={more}>+</button>
</span>

<style>
  .stepper { display: inline-flex; align-items: center; border: 1px solid var(--border); border-radius: var(--radius); background: var(--panel); }
  .arrow { padding: 0 0.15rem 0 0.4rem; color: var(--muted); font-size: 0.8rem; }
  .stepper button { border: none; background: transparent; padding: 0.2rem 0.45rem; min-width: 1.6rem; }
  .stepper button:hover:not(:disabled) { background: var(--panel-2); }
  .stepper .count { display: inline-grid; justify-items: center; padding: 0.2rem 0.25rem; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .stepper .count > span { grid-area: 1 / 1; }
  .stepper .count:disabled { opacity: 1; color: inherit; cursor: default; }
  .widest { visibility: hidden; }
</style>
