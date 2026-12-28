<script lang="ts">
  // Tlačítko v pravém horním rohu plochy stromu: strom vyplní celé okno programu.
  import Icon from "$lib/Icon.svelte";
  import { fullTree } from "./state.svelte";
  import { tx } from "./texts";

  let { top = 0 }: { /** Výška lišty nad plochou, leží-li uvnitř téhož prvku. */ top?: number } = $props();
</script>

{#if !fullTree.on}
  <button style:top="calc({top}px + 0.75rem)" onclick={fullTree.open} title={tx().open} aria-label={tx().open} data-full-tree="open"><Icon name="enlarge" size={18} /></button>
{/if}

<style>
  button {
    position: absolute; right: 0.75rem; z-index: 5; display: flex; padding: 0.4rem;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); color: var(--muted);
  }
  button:hover { background: var(--panel-2); color: var(--ink); }
</style>
