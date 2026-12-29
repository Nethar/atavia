<script lang="ts">
  // Legenda volby „Co je doložené“ v rohu stromu; do tisku ji kreslí svg.ts.
  import { t } from "$lib/i18n";
  import { EXTRA_ICONS, type LegendParts } from "./rows";
  import { tx } from "./texts";

  let {
    parts,
    height = $bindable(0),
    raised = false,
    onclose,
  }: {
    parts: LegendParts;
    /** Výška legendy v px (strom jí nechá místo). */
    height?: number;
    /** V úzkém stromu stojí nad ovládáním přiblížení, vedle něj by se nevešla. */
    raised?: boolean;
    /** Vypne volbu a vrátí obyčejný strom. */
    onclose: () => void;
  } = $props();
</script>

<div class="legend" class:raised data-evidence-legend bind:offsetHeight={height}>
  <span><i class="record">✓</i>{tx().record}</span>
  <span><i class="known"></i>{tx().known}</span>
  <span><i class="unknown"></i>{tx().unknown}</span>
  {#if parts.unverified}<span data-legend-unverified><b class="name">{tx().nameSample}</b>{tx().unverifiedParent.parent}</span>{/if}
  <span class="letters">
    {#each ["birth", "marriage", "death"] as const as k (k)}<span><b>{tx().letters[k]}</b> {tx().names[k]}</span>{/each}
    {#each parts.extras as k (k)}<span><svg viewBox="4 4 13 12" aria-hidden="true"><path d={EXTRA_ICONS[k]} /></svg> {t().boxTokens[k]}</span>{/each}
  </span>
  <button onclick={onclose} title={tx().turnOff} aria-label={tx().turnOff}>✕</button>
</div>

<style>
  /* vpravo dole je ovládání přiblížení, legenda se před ním zalomí */
  .legend {
    position: absolute; left: 0.75rem; bottom: 0.75rem; z-index: 4; max-width: calc(100% - 24rem); box-sizing: border-box;
    display: flex; flex-wrap: wrap; gap: 0.3rem 1rem; padding: 0.45rem 0.75rem; pointer-events: none;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); font-size: 0.85rem;
  }
  .raised { bottom: 3.75rem; max-width: calc(100% - 1.5rem); }
  button { pointer-events: auto; margin-left: auto; padding: 0 0.35rem; border-color: transparent; background: transparent; color: var(--muted); }
  button:hover { background: var(--hover); }
  span { display: inline-flex; align-items: center; gap: 0.4rem; white-space: nowrap; }
  i { width: 1.5rem; height: 1rem; border-radius: 4px; font: 700 0.7rem/1rem var(--font); text-align: center; }
  .record { background: var(--record); color: var(--record-ink); }
  .known { background: var(--known); }
  .name { padding: 0 0.4rem; border-radius: 4px; background: var(--known); color: var(--known-ink); font: 600 0.75rem/1rem var(--font-name); }
  .unknown { background: var(--nothing); }
  svg { width: 1rem; height: 0.92rem; }
  path { fill: none; stroke: currentColor; stroke-width: 1.2; stroke-linecap: round; stroke-linejoin: round; }
  .letters { flex-wrap: wrap; gap: 0.7rem; color: var(--muted); }
  .letters span { gap: 0.25rem; }
</style>
