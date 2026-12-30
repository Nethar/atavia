<script lang="ts">
  // Oddíl okna Nastavení: které příjmení se ukazuje u žen. Platí hned, bez čekání na zavření okna.
  import { nameMode, setBirthSurnameMode } from "$lib/nameDisplay.svelte";
  import { tx } from "./texts";
  import type { SettingsProps } from "../types";

  const {}: SettingsProps = $props();
</script>

<div class="options" role="radiogroup" aria-label={tx().title}>
  <button type="button" role="radio" aria-checked={!nameMode.birth} class:on={!nameMode.birth} data-name-mode="married" onclick={() => setBirthSurnameMode(false)}>{tx().married}</button>
  <button type="button" role="radio" aria-checked={nameMode.birth} class:on={nameMode.birth} data-name-mode="birth" onclick={() => setBirthSurnameMode(true)}>{tx().birth}</button>
</div>
<p class="hint">{tx().hint}</p>

<style>
  .options { display: flex; gap: 0.5rem; flex-wrap: wrap; margin: 0.3rem 0; }
  .options button { padding: 0.4rem 0.8rem; border: var(--line) solid var(--border); border-radius: var(--radius-lg); background: var(--panel); color: var(--ink); }
  .options button.on { border-color: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 35%, transparent); }
  .hint { color: var(--muted); font-size: 0.85rem; }
</style>
