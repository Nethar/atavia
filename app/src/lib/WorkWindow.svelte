<script lang="ts" generics="Step extends string">
  // Okno s postupem dlouhé práce a tlačítkem Zrušit; stejné pro ukládání webu i knihu rodu.
  // Okno, ze kterého práce běží, má mezitím být `inert`.
  import Modal from "./Modal.svelte";
  import type { Work } from "./work.svelte";

  let { work, title, steps, cancelLabel }: { work: Work<Step>; title: string; steps: Record<Step, string>; cancelLabel: string } = $props();
</script>

{#if work.progress}
  <div class="saving">
    <Modal {title} onclose={work.cancel} keepOnBackdrop>
      <p class="step"><span role="status">{steps[work.progress.step]}</span> <span>{Math.round(work.progress.part * 100)} %</span></p>
      <progress max="1" value={work.progress.part}></progress>
      {#snippet footer()}
        <button onclick={work.cancel} disabled={!work.cancellable}>{cancelLabel}</button>
      {/snippet}
    </Modal>
  </div>
{/if}

<style>
  /* okno s postupem se objeví až po chvilce, při rychlém uložení tak jen neproblikne */
  .saving { position: relative; z-index: 21; animation: appear 0.15s 0.25s backwards; }
  @keyframes appear { from { opacity: 0; } }
  .step { display: flex; justify-content: space-between; gap: 1rem; margin: 0 0 0.5rem; }
  progress { width: 100%; }
</style>
