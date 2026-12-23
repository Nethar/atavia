<script lang="ts">
  // Úzký proužek místo skrytého seznamu osob: rozbalí ho tlačítko na stejném místě,
  // kde se seznam skrývá, i kliknutí kamkoli do proužku.
  import Icon from "$lib/Icon.svelte";
  import { t } from "$lib/i18n";
  import { withKeys } from "$lib/keys";
  import { tx } from "./texts";
  let { count, onshow, onadd }: { count: number; onshow: () => void; onadd: () => void } = $props();
</script>

<div class="strip" data-list-strip>
  <button class="toggle" onclick={onshow} title={withKeys(tx().showList)} aria-label={withKeys(tx().showList)} data-list-toggle><Icon name="panelShow" size={18} /></button>
  <button class="add" onclick={onadd} title={t().list.addPersonTitle} aria-label={t().list.addPersonTitle}>+</button>
  <button class="label" onclick={onshow} title={withKeys(tx().showList)}><span>{tx().listLabel(count)}</span></button>
</div>

<style>
  .strip {
    flex: none; width: 2.75rem; display: flex; flex-direction: column; align-items: center; gap: 0.4rem;
    padding-top: 0.5rem; background: var(--panel); border-right: 1px solid var(--border);
  }
  .toggle, .add { display: flex; align-items: center; justify-content: center; width: 2rem; height: 2rem; padding: 0; flex: none; }
  .toggle { border-color: transparent; background: transparent; }
  .toggle:hover { background: var(--hover); }
  .add { font-size: 1.25rem; line-height: 1; }
  .label {
    flex: 1; min-height: 0; width: 100%; display: flex; justify-content: center; align-items: flex-start; overflow: hidden;
    padding: 0.4rem 0; border: none; border-radius: 0; background: transparent; color: var(--muted); font-size: 0.85rem;
  }
  .label:hover { background: var(--hover); color: var(--ink); }
  .label span { writing-mode: vertical-rl; transform: rotate(180deg); white-space: nowrap; }
</style>
