<script lang="ts">
  // Koho máte otevřeného, i když je karta odrolovaná: jméno s roky vedle záložek
  // Karta osoby a Strom. Kliknutím se karta vrátí na začátek.
  import { t } from "$lib/i18n";
  import { cardName } from "./state.svelte";

  const shown = $derived(cardName.shown);
</script>

<!-- místo je vyhrazené pořád a jméno je v něm absolutně, takže řádek nikdy nezmění výšku ani záložky -->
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
  .place { position: relative; flex: 1 1 0; min-width: 0; margin-left: 0.8rem; container-type: inline-size; }
  button {
    position: absolute; left: 0; top: 0; bottom: 0; max-width: 100%; box-sizing: border-box;
    display: flex; align-items: center; gap: 0.5rem; padding: 0 0.6rem; border: none; border-radius: 0;
    background: transparent; box-shadow: none; color: var(--ink); white-space: nowrap;
  }
  button:hover { background: var(--hover); }
  .dot { flex: none; width: 0.55rem; height: 0.55rem; border-radius: 50%; background: var(--unknown); }
  .Male .dot { background: var(--male); }
  .Female .dot { background: var(--female); }
  strong { min-width: 0; overflow: hidden; text-overflow: ellipsis; font-family: var(--font-name); font-weight: 600; }
  .years { flex: none; color: var(--muted); font-variant-numeric: tabular-nums; }
  /* v úzkém okně má přednost jméno, roky jsou v bublině */
  @container (max-width: 16rem) { .years { display: none; } }
</style>
