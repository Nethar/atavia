<script lang="ts">
  // Řádek pod neověřenou událostí: značka s vlastním křížkem a co přesně a proč ověřit.
  // Křížek je uvnitř značky, aby se nespletl s křížkem, který odebere celou událost.
  import { onMount } from "svelte";
  import type { EventData } from "$lib/types";
  import { rowKeys } from "$lib/rowKeys";
  import { takeJump } from "./jump";
  import { tx } from "./texts";

  let { event = $bindable() }: { event: EventData } = $props();
  let what: HTMLInputElement;

  onMount(() => {
    if (takeJump()) what.focus();
  });
</script>

<div class="verify-note" use:rowKeys>
  <span class="tag" title={tx().markTitle}>
    {tx().mark}
    <button type="button" tabindex="-1" data-row-remove title={tx().clear} aria-label={tx().clear} onclick={() => (event.unverified = false)}>✕</button>
  </span>
  <input class="what" bind:this={what} bind:value={event.verify_note} aria-label={tx().what} placeholder={tx().whatPlaceholder} />
</div>

<style>
  .verify-note { display: flex; align-items: center; gap: 0.4rem; font-size: 0.85rem; }
  .tag {
    display: inline-flex; align-items: center; flex: none; white-space: nowrap; padding-left: 0.5rem;
    border-radius: 999px; background: var(--warn-bg); color: var(--warn-ink);
  }
  .tag button {
    border: none; border-radius: 999px; background: transparent; color: inherit;
    padding: 0.15rem 0.5rem 0.15rem 0.35rem; font-size: 0.75rem;
  }
  .tag button:hover { background: color-mix(in srgb, var(--warn-ink) 20%, transparent); }
  .verify-note input.what { flex: 1; min-width: 0; background: var(--warn-bg); color: var(--warn-ink); }
</style>
