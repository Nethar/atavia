<script lang="ts">
  // Koho máte otevřeného, i když je karta odrolovaná: jméno s roky na úzkém proužku
  // přilepeném k hornímu okraji karty. Kliknutím se karta vrátí na začátek.
  import { t } from "$lib/i18n";
  import { cardName } from "./state.svelte";

  const shown = $derived(cardName.shown);
</script>

<!-- přilepený prvek nemá výšku a proužek z něj jen přečnívá, takže se karta pod ním nepohne -->
<div class="place">
  {#if shown}
    <button
      class={shown.sex}
      onclick={shown.toTop}
      title={[shown.name, shown.dates, t().card.backToTop].filter(Boolean).join("\n")}
      data-card-name
    >
      <span class="dot" aria-hidden="true"></span>
      <strong>{shown.name}</strong>
      {#if shown.years}<span class="years">{shown.years}</span>{/if}
    </button>
  {/if}
</div>

<style>
  /* přes vnitřní okraje plochy karty (.detail v +page.svelte) */
  .place { position: sticky; top: calc(-1 * var(--detail-y)); z-index: 5; height: 0; margin: 0 calc(-1 * var(--detail-x)); }
  button {
    display: flex; align-items: center; gap: 0.5rem; width: 100%; height: 2.1rem; box-sizing: border-box; padding: 0 var(--detail-x);
    border: none; border-bottom: 1px solid var(--border); border-radius: 0; background: var(--panel); box-shadow: var(--shadow-sm);
    color: var(--ink); white-space: nowrap;
  }
  button:hover { background: var(--panel-2); }
  .dot { flex: none; width: 0.55rem; height: 0.55rem; border-radius: 50%; background: var(--unknown); }
  .Male .dot { background: var(--male); }
  .Female .dot { background: var(--female); }
  strong { min-width: 0; overflow: hidden; text-overflow: ellipsis; font-family: var(--font-name); font-weight: 600; }
  .years { flex: none; color: var(--muted); font-variant-numeric: tabular-nums; }
</style>
