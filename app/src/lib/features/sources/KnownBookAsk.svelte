<script lang="ts">
  // Dotaz při uložení: nová kniha má stejnou signaturu nebo název jako jiná v rodokmenu,
  // ale některý údaj se liší. Zavření okna vrátí k úpravám, nic se neuloží.
  import Modal from "$lib/Modal.svelte";
  import type { BookCheck } from "./knownBook.svelte";
  import { sourceById, sourceLabel, toBody } from "./state.svelte";
  import { tx } from "./texts";

  let { check }: { check: BookCheck } = $props();
  const open = $derived(check.open);
</script>

{#if open}
  <div use:toBody>
    <Modal title={tx().knownTitle} keepOnLeave onclose={() => open.answer("cancel")}>
      <p><span class="muted">{tx().knownOld}</span><br />{sourceLabel(sourceById(open.id))}</p>
      <p><span class="muted">{tx().knownNew}</span><br />{sourceLabel(open.data)}</p>
      <p class="muted">{tx().knownNote}</p>
      {#snippet footer()}
        <button onclick={() => open.answer("new")}>{tx().knownAdd}</button>
        <button class="primary" onclick={() => open.answer("use")}>{tx().knownUse}</button>
      {/snippet}
    </Modal>
  </div>
{/if}

<style>
  p { margin: 0 0 0.7rem; overflow-wrap: anywhere; }
  .muted { color: var(--muted); }
</style>
