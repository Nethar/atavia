<script lang="ts">
  // Tip dne: krátká rada k programu, s možností vypnout tipy při spuštění.
  import { untrack } from "svelte";
  import Modal from "$lib/Modal.svelte";
  import { nextTipIndex, openHelp, setTipsAtStart, tipsAtStart } from "./help";
  import { TUTORIAL_TIP, tips, tx } from "./texts";
  import { anyTipSeen, resetTips } from "$lib/tips/tips.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let index = $state(untrack(() => nextTipIndex(tips().length)));
  let atStart = $state(tipsAtStart());
  let reset = $state(false);

  function move(step: number) {
    index = (index + step + tips().length) % tips().length;
    localStorage.setItem("tipIndex", String(index));
  }
</script>

<Modal title={tx().tipTitle} {onclose}>
  <div class="tip">
    <span class="bulb" aria-hidden="true">💡</span>
    <div>
      <p>{tips()[index]}</p>
      {#if index === TUTORIAL_TIP}
        <button class="open" onclick={() => openHelp("navod-matriky")}>{tx().openTutorial}</button>
      {/if}
    </div>
  </div>
  <p class="muted small">{tx().tipCounter(index + 1, tips().length)}</p>
  <label class="small">
    <input type="checkbox" bind:checked={atStart} onchange={() => setTipsAtStart(atStart)} />
    {tx().showAtStart}
  </label>
  {#if anyTipSeen()}
    <p class="small"><button class="link" onclick={() => { resetTips(); reset = true; }}>{tx().resetTips}</button></p>
  {:else if reset}
    <p class="small muted">{tx().tipsReset}</p>
  {/if}
  {#snippet footer()}
    <button class="link" onclick={() => openHelp("")}>{tx().moreHelp}</button>
    <button onclick={() => move(-1)}>{tx().previous}</button>
    <button onclick={() => move(1)}>{tx().next}</button>
    <button class="primary" onclick={onclose}>{tx().close}</button>
  {/snippet}
</Modal>

<style>
  .tip { display: flex; gap: 0.75rem; align-items: flex-start; max-width: 30rem; }
  .bulb { font-size: 1.8rem; line-height: 1; }
  .tip p { margin: 0; font-size: 1.05rem; }
  .open { margin-top: 0.7rem; }
</style>
