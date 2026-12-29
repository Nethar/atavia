<script lang="ts">
  // Tlačítko „⚙ Nastavení“ na liště stromu: otevře a zavře panel vpravo.
  import { t } from "$lib/i18n";
  import { settingsPanel } from "./settingsPanelState.svelte";

  /** Lišta je úzká: jen ozubené kolo, název je v bublině. */
  let { short = false }: { short?: boolean } = $props();
</script>

<button class="settings" class:on={settingsPanel.open} aria-expanded={settingsPanel.open} title={short ? `${t().tree.settings}: ${t().tree.settingsTitle}` : t().tree.settingsTitle} aria-label={t().tree.settings} data-tree-settings onclick={settingsPanel.toggle}>
  <span aria-hidden="true">⚙</span>{#if !short}&nbsp;{t().tree.settings}{/if}
</button>

<style>
  .settings { white-space: nowrap; }
  .settings.on { border-color: var(--accent); color: var(--accent); background: var(--selected); }
</style>
