<script lang="ts">
  // Vysvětlivka barev pod seznamem osob, když je zvýraznění příbuzných zapnuté.
  // Kliknutím se sbalí na jeden řádek s barvami (místo na malém monitoru), volba se pamatuje.
  import { KIN_KINDS, kinHighlight } from "./kin.svelte";
  import { tx } from "./texts";
  import { marks, markPrefs } from "../marks/marks.svelte";
  import { tx as marksTx } from "../marks/texts";

  // značka ▲ přímých předků domovské osoby (Nastavení › Karta osoby)
  const ancestors = $derived(markPrefs.ancestors && marks.ancestors.size > 0);

  const KEY = "kinLegend";
  let open = $state(localStorage.getItem(KEY) !== "closed");
  function toggle() {
    open = !open;
    localStorage.setItem(KEY, open ? "open" : "closed");
  }
</script>

{#if kinHighlight.on || ancestors}
  <button class="legend small muted" class:full={open} aria-expanded={open} title={open ? tx().legendClose : tx().legendOpen} onclick={toggle} data-kin-legend>
    {#if !open}<span class="name">{tx().legend}</span>{/if}
    {#if kinHighlight.on}
      {#each KIN_KINDS as kind (kind)}
        <span><span class="swatch" style="background: {kinHighlight.colors[kind]}"></span>{#if open}{tx().groups[kind]}{/if}</span>
      {/each}
    {/if}
    {#if ancestors}<span data-legend="ancestor"><span class="mark">▲</span>{#if open}{marksTx().ancestor}{/if}</span>{/if}
    <span class="arrow" aria-hidden="true"></span>
  </button>
{/if}

<style>
  .legend {
    position: relative; flex: none; display: flex; flex-wrap: wrap; gap: 0.15rem 0.6rem; width: 100%; margin: 0; padding: 0.35rem 1.6rem 0.35rem 0.75rem;
    border: none; border-top: 1px solid var(--border); border-radius: 0; background: transparent; text-align: left;
  }
  .legend:hover { background: var(--hover); }
  .legend:not(.full) { flex-wrap: nowrap; align-items: center; gap: 0.35rem; }
  .legend > span { display: inline-flex; align-items: center; gap: 0.25rem; }
  .legend .name { margin-right: 0.3rem; }
  .mark { font-size: 0.65rem; }
  .swatch { width: 0.6rem; height: 0.6rem; border-radius: 0.15rem; }
  /* šipka ukazuje, kam se vysvětlivky pohnou: dolů se sbalí, nahoru rozbalí */
  .legend > .arrow { position: absolute; right: 0.75rem; top: 0.75rem; border: 0.28rem solid transparent; border-top-color: currentColor; border-bottom-width: 0; }
  .legend:not(.full) > .arrow { top: calc(50% - 0.14rem); border-top-width: 0; border-bottom: 0.28rem solid currentColor; }
</style>
