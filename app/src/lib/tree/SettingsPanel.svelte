<script lang="ts">
  // Panel „Nastavení stromu“ vpravo vedle stromu. Změny se projeví hned, strom zůstává vidět.
  // Obsah (oddíly s nadpisem <h3>) dodá volající podle druhu stromu.
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n";
  import { settingsPanel } from "./settingsPanelState.svelte";

  let { children }: { children: Snippet } = $props();
</script>

<aside class="tree-settings" aria-label={t().tree.settingsHeading}>
  <div class="head">
    <strong>{t().tree.settingsHeading}</strong>
    <button class="close" onclick={settingsPanel.close} title={t().common.close} aria-label={t().common.close}>✕</button>
  </div>
  {@render children()}
</aside>

<style>
  .tree-settings {
    width: 17.5rem; flex: none; box-sizing: border-box; overflow-y: auto;
    display: flex; flex-direction: column; gap: 0.55rem; padding: 0.75rem 0.9rem 1rem;
    background: var(--panel); border-left: 1px solid var(--border); font-size: 0.88rem;
  }
  .head { display: flex; align-items: center; justify-content: space-between; }
  .head strong { font-size: 0.98rem; }
  .close { border: none; background: none; padding: 0.15rem 0.35rem; font-size: 1rem; color: var(--muted); }
  .close:hover { color: var(--text); background: var(--hover); }
  .tree-settings :global(h3) {
    margin: 0.3rem 0 0; padding-top: 0.6rem; border-top: 1px solid var(--border);
    font-size: 0.72rem; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted);
  }
  .tree-settings :global(label) { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; color: var(--muted); font-size: 0.85rem; }
  .tree-settings :global(label.check) { justify-content: flex-start; gap: 0.45rem; color: var(--text); }
  .tree-settings :global(label.check input) { width: auto; flex: none; }
  .tree-settings :global(label.sub) { margin-left: 1.4rem; }
  .tree-settings :global(select) { width: 9.5rem; }
  .tree-settings :global(.row-button) { align-self: flex-start; }
</style>
