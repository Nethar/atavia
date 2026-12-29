<script lang="ts">
  // Tlačítko „Co je doložené“ na liště stromu předků: vidět je i se zavřeným panelem Nastavení.
  import Icon from "$lib/Icon.svelte";
  import { tx as barTx } from "$lib/features/side-bar/texts";
  import { EVIDENCE_ICON, EVIDENCE_WORDS } from "$lib/tree/toolbar";
  import { tx } from "./texts";

  /** `width` je šířka lišty: v užší má tlačítko krátký název jako v levém pruhu, v nejužší jen ikonu. */
  let { on = $bindable(), width }: { on: boolean; width: number } = $props();
  const label = $derived(width >= EVIDENCE_WORDS ? tx().option : width >= EVIDENCE_ICON ? barTx().short.evidence : "");
</script>

<button class="proven" class:on aria-pressed={on} title={label === tx().option ? tx().optionTitle : `${tx().option}: ${tx().optionTitle}`} aria-label={tx().option} data-option="evidence" onclick={() => (on = !on)}>
  <Icon name="proven" size={17} />{#if label}<span>{label}</span>{/if}
</button>

<style>
  .proven { display: inline-flex; align-items: center; gap: 0.35rem; white-space: nowrap; }
  /* zapnuté má barvu doložených řádků ve stromu */
  .proven.on { border-color: #2a7a45; background: #2a7a45; color: #fff; }
</style>
