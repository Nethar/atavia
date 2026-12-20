<script lang="ts">
  // Tlačítko s rozbalovacím panelem (např. „Vzhled ▾“ nad stromem). Panel zavře klik
  // mimo něj nebo Esc; obsah (volby) dodá volající.
  import type { Snippet } from "svelte";

  // children dostanou funkci close: tlačítko, které otevírá okno, panel nejdřív zavře
  let { label, title, children }: { label: string; title?: string; children: Snippet<[() => void]> } = $props();

  let open = $state(false);
  let box = $state<HTMLDivElement | null>(null);

  function outside(e: PointerEvent) {
    if (open && box && !box.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={(e) => e.key === "Escape" && (open = false)} />

<div class="drop" bind:this={box}>
  <button class="drop-button" class:on={open} {title} aria-expanded={open} onclick={() => (open = !open)}>{label}</button>
  {#if open}
    <div class="panel" role="dialog" aria-label={label}>
      {@render children(() => (open = false))}
    </div>
  {/if}
</div>

<style>
  .drop { position: relative; display: inline-block; }
  /* šipka jen kresbou, aby text tlačítka zůstal „Vzhled“ */
  .drop-button::after { content: " ▾"; font-size: 0.8em; color: var(--muted); }
  .drop-button.on { border-color: var(--accent); }
  .panel {
    position: absolute; right: 0; top: calc(100% + 0.3rem); z-index: 15; /* pod okny (Modal 20) */ min-width: 15rem;
    display: flex; flex-direction: column; gap: 0.6rem; padding: 0.75rem;
    background: var(--panel); border: 1px solid var(--border); border-radius: var(--radius);
    box-shadow: var(--shadow);
  }
</style>
