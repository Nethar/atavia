<script lang="ts">
  // Oddíl okna Nastavení: úpravy přímo na kartě osoby.
  import { untrack } from "svelte";
  import type { SettingsProps } from "../types";
  import {
    cardLayout,
    cardMiniTree,
    cardSectionsMoved,
    cardYears,
    inlineCardEditing,
    resetCardSections,
    setCardLayout,
    setCardMiniTree,
    setCardYears,
    setInlineCardEditing,
    type CardLayout,
  } from "./prefs.svelte";
  import { tx } from "./texts";

  let { onsave }: SettingsProps = $props();
  let inline = $state(inlineCardEditing());
  let years = $state(cardYears());
  let layout = $state<CardLayout>(cardLayout());
  let mini = $state(cardMiniTree());
  untrack(() => onsave)(() => {
    setInlineCardEditing(inline);
    setCardYears(years);
    setCardLayout(layout);
    setCardMiniTree(mini);
  });
</script>

<label class="check">
  <input id="card-edit-inline" type="checkbox" bind:checked={inline} />
  {tx().inline}
</label>
<p class="muted small">{tx().inlineHint}</p>
<label class="check">
  <input id="card-years" type="checkbox" bind:checked={years} />
  {tx().years}
</label>
<p class="muted small">{tx().yearsHint}</p>
<label class="check">
  <input id="card-mini-tree" type="checkbox" bind:checked={mini} />
  {tx().miniTree}
</label>
<p class="muted small">{tx().miniTreeHint}</p>
<label class="row">
  {tx().layout}
  <select id="card-layout" bind:value={layout}>
    <option value="auto">{tx().layoutAuto}</option>
    <option value="one">{tx().layoutOne}</option>
    <option value="two">{tx().layoutTwo}</option>
    <option value="three">{tx().layoutThree}</option>
  </select>
</label>
<p class="muted small">{tx().layoutHint}</p>
{#if cardSectionsMoved()}<button type="button" onclick={resetCardSections} title={tx().resetSectionsTitle}>{tx().resetSections}</button>{/if}

<style>
  .check { display: flex; gap: 0.4rem; align-items: center; margin: 0.25rem 0; }
  .row { display: flex; gap: 0.5rem; align-items: center; margin: 0.75rem 0 0.25rem; }
</style>
