<script lang="ts">
  // Křížek v rohu stromu na celé ploše okna; totéž udělá Esc.
  import { fullTree } from "./state.svelte";
  import { tx } from "./texts";
</script>

<button onclick={fullTree.close} title={tx().close} aria-label={tx().close} data-full-tree="close"><span aria-hidden="true">✕</span> <kbd>Esc</kbd></button>

<style>
  button {
    position: absolute; top: 0.75rem; right: 0.75rem; z-index: 7; display: flex; align-items: center; gap: 0.45rem; padding: 0.35rem 0.6rem;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow);
  }
  button:hover { background: var(--panel-2); }
  kbd { font: inherit; font-size: 0.75rem; padding: 0 0.3rem; border: 1px solid var(--border); border-radius: 4px; color: var(--muted); }
</style>
