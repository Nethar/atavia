<script lang="ts">
  // Tlačítko „⚙ Nastavení“ na liště stromu: otevře a zavře panel vpravo.
  import { t } from "$lib/i18n";
  import { settingsPanel } from "./settingsPanelState.svelte";
</script>

<button class="settings" class:on={settingsPanel.open} aria-expanded={settingsPanel.open} title={t().tree.settingsTitle} data-tree-settings onclick={settingsPanel.toggle}>
  <span aria-hidden="true">⚙</span> {t().tree.settings}
</button>

<style>
  .settings { white-space: nowrap; }
  .settings.on { border-color: var(--accent); color: var(--accent); background: var(--selected); }
</style>
