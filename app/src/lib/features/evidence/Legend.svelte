<script lang="ts">
  // Legenda volby „Co je doložené“ v rohu stromu; do tisku ji kreslí svg.ts.
  import { tx } from "./texts";
</script>

<div class="legend" data-evidence-legend>
  <span><i class="record">✓</i>{tx().record}</span>
  <span><i class="known"></i>{tx().known}</span>
  <span><i class="unknown"></i>{tx().unknown}</span>
  <span class="letters">
    {#each ["birth", "marriage", "death"] as const as k (k)}<span><b>{tx().letters[k]}</b> {tx().names[k]}</span>{/each}
  </span>
</div>

<style>
  /* vpravo dole je ovládání přiblížení, legenda se před ním zalomí */
  .legend {
    position: absolute; left: 0.75rem; bottom: 0.75rem; z-index: 4; max-width: calc(100% - 24rem); box-sizing: border-box;
    display: flex; flex-wrap: wrap; gap: 0.3rem 1rem; padding: 0.45rem 0.75rem; pointer-events: none;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); font-size: 0.85rem;
  }
  span { display: inline-flex; align-items: center; gap: 0.4rem; white-space: nowrap; }
  i { width: 1.5rem; height: 1rem; border-radius: 4px; font: 700 0.7rem/1rem var(--font); text-align: center; }
  .record { background: var(--record); color: var(--record-ink); }
  .known { background: var(--known); }
  .unknown { background: var(--nothing); }
  .letters { gap: 0.7rem; color: var(--muted); }
  .letters span { gap: 0.25rem; }
</style>
