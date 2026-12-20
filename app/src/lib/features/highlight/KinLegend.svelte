<script lang="ts">
  // Vysvětlivka barev pod seznamem osob, když je zvýraznění příbuzných zapnuté.
  import { KIN_KINDS, kinHighlight } from "./kin.svelte";
  import { tx } from "./texts";
  import { marks, markPrefs } from "../marks/marks.svelte";
  import { tx as marksTx } from "../marks/texts";

  // značka ▲ přímých předků domovské osoby (Nastavení › Karta a strom)
  const ancestors = $derived(markPrefs.ancestors && marks.ancestors.size > 0);
</script>

{#if kinHighlight.on || ancestors}
  <div class="legend small muted">
    {#if kinHighlight.on}
      {#each KIN_KINDS as kind (kind)}
        <span><span class="swatch" style="background: {kinHighlight.colors[kind]}"></span>{tx().groups[kind]}</span>
      {/each}
    {/if}
    {#if ancestors}<span data-legend="ancestor"><span class="mark">▲</span>{marksTx().ancestor}</span>{/if}
  </div>
{/if}

<style>
  .legend { display: flex; flex-wrap: wrap; gap: 0.15rem 0.6rem; padding: 0.35rem 0.75rem; border-top: 1px solid var(--border); }
  .legend > span { display: inline-flex; align-items: center; gap: 0.25rem; }
  .mark { font-size: 0.65rem; }
  .swatch { width: 0.6rem; height: 0.6rem; border-radius: 0.15rem; }
</style>
