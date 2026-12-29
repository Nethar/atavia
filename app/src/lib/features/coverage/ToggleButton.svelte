<script lang="ts">
  // Tlačítko Pokrytí na liště vějíře (jako „Co je doložené“ u ostatních stromů).
  import { settingsPanel } from "$lib/tree/settingsPanelState.svelte";
  import { tx } from "./texts";

  let { on = $bindable() }: { on: boolean } = $props();
  function toggle() {
    on = !on;
    // pruhy jsou na místě panelu Nastavení
    if (on) settingsPanel.close();
  }
</script>

<button class="coverage-toggle" class:on aria-pressed={on} title={tx().buttonTitle} data-option="coverage" onclick={toggle}>{tx().button}</button>

<style>
  .coverage-toggle { white-space: nowrap; }
  .coverage-toggle.on { border-color: var(--accent); background: var(--accent); color: var(--accent-ink); }
</style>
