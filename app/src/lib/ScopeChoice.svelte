<script lang="ts">
  // Okno otázky „komu se úprava týká“ (viz scopeQuestion.svelte.ts).
  import Modal from "./Modal.svelte";
  import { t } from "$lib/i18n";
  import { scopeChoice } from "./scopeQuestion.svelte";

  function pick(i: number | null) {
    const q = scopeChoice.open;
    scopeChoice.open = null;
    q?.resolve(i);
  }
</script>

{#if scopeChoice.open}
  {@const q = scopeChoice.open}
  <Modal title={q.title} onclose={() => pick(null)}>
    <p class="text">{q.text}</p>
    <div class="options">
      {#each q.options as o, i (i)}
        <button class:primary={o.primary} data-scope={i} onclick={() => pick(i)}>{o.label}</button>
      {/each}
    </div>
    {#snippet footer()}
      <span style="flex: 1"></span>
      <button onclick={() => pick(null)}>{t().common.cancel}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .text { margin: 0 0 0.9rem; max-width: 34rem; overflow-wrap: anywhere; }
  .options { display: flex; flex-direction: column; gap: 0.5rem; }
  .options button { text-align: left; padding: 0.55rem 0.8rem; white-space: normal; }
</style>
