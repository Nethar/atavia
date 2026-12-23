<script lang="ts">
  // Dotaz před vložením velkého obrázku z disku: uložit ho jako úsporné JPG?
  import Modal from "$lib/Modal.svelte";
  import { toBody } from "../sources/state.svelte";
  import { fileName, sizeLabel } from "./api";
  import { answerShrink, shrinkQuestion } from "./shrink.svelte";
  import { tx } from "./shrinkTexts";

  let remember = $state(false);
  const question = $derived(shrinkQuestion.open);

  function answer(yes: boolean, keep = remember) {
    remember = false;
    answerShrink(yes, keep);
  }
</script>

{#if question}
  <div use:toBody>
    <!-- zavření křížkem nebo Esc vloží soubor beze změny a nic si nepamatuje -->
    <Modal title={tx().askTitle} onclose={() => answer(false, false)}>
      <p>{question.paths.length === 1 ? tx().askOne(fileName(question.paths[0])) : tx().askMany(question.paths.length)}</p>
      <p class="sizes"><span>{sizeLabel(question.before)}</span> → <strong>{sizeLabel(question.after)}</strong></p>
      <p class="muted">{tx().askNote}</p>
      <label><input type="checkbox" bind:checked={remember} /> {tx().askRemember} <span class="muted">{tx().askRememberHint}</span></label>
      {#snippet footer()}
        <button onclick={() => answer(false)}>{tx().askNo}</button>
        <button class="primary" onclick={() => answer(true)}>{tx().askYes}</button>
      {/snippet}
    </Modal>
  </div>
{/if}

<style>
  p { margin: 0 0 0.7rem; overflow-wrap: anywhere; }
  .sizes { font-size: 1.15rem; }
  .sizes span, .muted { color: var(--muted); }
</style>
