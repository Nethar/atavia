<script lang="ts">
  // Řádek „Co ověřit“ pod neověřenou událostí: co přesně a proč je nejisté.
  import type { EventData } from "$lib/types";
  import { tx } from "./texts";

  let { event = $bindable() }: { event: EventData } = $props();
</script>

<label class="verify-note" title={tx().markTitle}>
  <span>{tx().what}</span>
  <input class="what" bind:value={event.verify_note} placeholder={tx().whatPlaceholder} />
</label>

<style>
  .verify-note { display: flex; align-items: center; gap: 0.4rem; color: var(--warn-ink); font-size: 0.85rem; }
  span { white-space: nowrap; }
  .verify-note input.what { flex: 1; min-width: 0; background: var(--warn-bg); color: var(--warn-ink); }
</style>
