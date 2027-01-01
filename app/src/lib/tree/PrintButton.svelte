<script lang="ts">
  // Tlačítko „Tisk a export…“ na liště stromu a vějíře; v úzké liště jen ikona tiskárny.
  import Icon from "$lib/Icon.svelte";
  import { t } from "$lib/i18n";
  import { shortcut } from "$lib/keys";

  let { short, disabled, onclick }: { short: boolean; disabled: boolean; onclick: () => void } = $props();
</script>

<button class="print-btn" title={short ? `${t().tree.printExport} (${shortcut("Mod+P")})` : shortcut("Mod+P")} aria-label={t().tree.printExport} {disabled} {onclick} data-tree-print>
  {#if short}<Icon name="print" size={18} />{:else}{t().tree.printExport}{/if}
</button>

<style>
  .print-btn { white-space: nowrap; }
</style>
