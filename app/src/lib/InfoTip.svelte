<script lang="ts">
  // Ikona ⓘ s krátkou radou: rada se ukáže, když je nad ikonou myš, a zmizí, když myš odjede.
  // Kliknutí (dotyková obrazovka) ji ukáže také; zavře ji Esc nebo klik jinam.
  let { text, ...rest }: { text: string; [attr: string]: unknown } = $props();

  let hover = $state(false);
  let pinned = $state(false);
  let box = $state<HTMLSpanElement | null>(null);
  const open = $derived(hover || pinned);

  function outside(e: PointerEvent) {
    if (pinned && box && !box.contains(e.target as Node)) pinned = false;
  }
  function key(e: KeyboardEvent) {
    if (e.key === "Escape" && open) {
      hover = false;
      pinned = false;
    }
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={key} />

<span class="tip" bind:this={box} onmouseenter={() => (hover = true)} onmouseleave={() => (hover = false)} role="presentation">
  <button type="button" class="i" aria-label={text} aria-expanded={open} onclick={() => (pinned = !pinned)} onblur={() => (pinned = false)} {...rest}>ⓘ</button>
  {#if open}<span class="bubble" role="note" data-info-tip>{text}</span>{/if}
</span>

<style>
  .tip { position: relative; display: inline-flex; }
  .i { border: none; background: transparent; padding: 0 0.15rem; color: var(--muted); cursor: help; font-size: 0.95rem; }
  .bubble {
    position: absolute; top: calc(100% + 0.2rem); left: 0; width: 22rem; max-width: 70vw; z-index: 5; margin: 0;
    padding: 0.35rem 0.55rem; font-size: 0.8rem; font-weight: normal; color: var(--ink); background: var(--panel);
    border: 1px solid var(--border-strong); border-radius: var(--radius); box-shadow: var(--shadow-sm);
    white-space: normal; text-align: left; pointer-events: none;
  }
</style>
