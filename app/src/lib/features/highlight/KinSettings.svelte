<script lang="ts">
  // Nastavení zvýraznění příbuzných v seznamu osob (zapnutí a barvy); ukládá se hned.
  import { KIN_KINDS, kinHighlight, resetKinColors, saveKinHighlight } from "./kin.svelte";
  import { tx } from "./texts";
  import type { SettingsProps } from "../types";

  // eslint-disable-next-line @typescript-eslint/no-unused-vars
  let {}: SettingsProps = $props();
</script>

<label><input type="checkbox" bind:checked={kinHighlight.on} onchange={saveKinHighlight} /> {tx().toggle}</label>
{#if kinHighlight.on}
  <div class="colors">
    {#each KIN_KINDS as kind (kind)}
      <label title={tx().color(tx().groups[kind])}>
        <span class="swatch" style="background: {kinHighlight.colors[kind]}"></span>
        <input type="color" bind:value={kinHighlight.colors[kind]} onchange={saveKinHighlight} />
        {tx().groups[kind]}
      </label>
    {/each}
    <button class="link" onclick={resetKinColors}>{tx().resetColors}</button>
  </div>
{/if}

<style>
  .colors { display: flex; flex-wrap: wrap; gap: 0.2rem 0.7rem; align-items: center; padding-left: 1.3rem; }
  .colors label { display: inline-flex; align-items: center; gap: 0.25rem; }
  .colors label { position: relative; cursor: pointer; }
  .swatch { width: 0.9rem; height: 0.9rem; border-radius: 0.2rem; border: 1px solid var(--border); }
  /* systémový výběr barvy se otevře klikem na štítek, samotné pole je skryté */
  input[type="color"] { position: absolute; left: 0; top: 0; width: 1px; height: 1px; opacity: 0; padding: 0; border: 0; }
  .link { border: none; background: transparent; text-decoration: underline; color: inherit; padding: 0; font-size: inherit; }
</style>
