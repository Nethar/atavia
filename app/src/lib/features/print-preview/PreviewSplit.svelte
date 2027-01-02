<script lang="ts">
  // Obsah okna tisku: vlevo volby, vpravo náhled stránek. Patří do `Modal` s `huge`.
  import type { Snippet } from "svelte";

  let { children, preview }: { children: Snippet; preview?: Snippet } = $props();
</script>

<div class="split">
  <div class="form">{@render children()}</div>
  {#if preview}<div class="sheet">{@render preview()}</div>{/if}
</div>

<style>
  .split { display: grid; grid-template-columns: 23rem minmax(0, 1fr); gap: 1.1rem; height: min(44rem, calc(90vh - 10rem)); }
  .form { display: flex; flex-direction: column; gap: 0.7rem; overflow-y: auto; min-height: 0; padding-right: 0.2rem; }
  .sheet { min-height: 0; }
  /* úzké okno: volby nahoře, náhled pod nimi */
  @media (max-width: 52rem) {
    .split { display: flex; flex-direction: column; height: auto; }
    .form { overflow: visible; }
    .sheet { height: 60vh; flex: none; }
  }
</style>
