<script lang="ts">
  // Oddíl okna Nastavení: meze kontrol údajů (Ancestry 1: Nastavení → Meze).
  import { untrack } from "svelte";
  import type { SettingsProps } from "../types";
  import { DEFAULT_LIMITS, loadLimits, normalizeLimits, saveLimits } from "./limits";
  import { tx } from "./texts";

  let { onsave }: SettingsProps = $props();
  const start = loadLimits();
  let limits = $state({ ...start, max_year: start.max_year ?? undefined });

  untrack(() => onsave)(() => saveLimits(normalizeLimits({ ...$state.snapshot(limits), max_year: limits.max_year ?? null })));

  function reset() {
    limits = { ...DEFAULT_LIMITS, max_year: undefined };
  }
</script>

<p class="muted small">{tx().hint}</p>
<div class="grid">
  <label for="limit-min-year">{tx().minYear}</label>
  <input id="limit-min-year" type="number" min="1" max="9999" bind:value={limits.min_year} />
  <label for="limit-max-year">{tx().maxYear}</label>
  <input id="limit-max-year" type="number" min="1" max="9999" bind:value={limits.max_year} placeholder={tx().maxYearEmpty} />
  <label for="limit-max-age">{tx().maxAge}</label>
  <input id="limit-max-age" type="number" min="20" max="200" bind:value={limits.max_age} />
  <label for="limit-min-parent">{tx().minParentAge}</label>
  <input id="limit-min-parent" type="number" min="1" max="100" bind:value={limits.min_parent_age} />
  <label for="limit-max-mother">{tx().maxMotherAge}</label>
  <input id="limit-max-mother" type="number" min="1" max="150" bind:value={limits.max_mother_age} />
  <label for="limit-max-father">{tx().maxFatherAge}</label>
  <input id="limit-max-father" type="number" min="1" max="150" bind:value={limits.max_father_age} />
</div>
<label class="check">
  <input id="limit-father-death" type="checkbox" bind:checked={limits.father_death} />
  {tx().fatherDeath}
</label>
<button class="link" onclick={reset}>{tx().reset}</button>

<style>
  .grid { display: grid; grid-template-columns: 1fr 7rem; gap: 0.35rem 0.6rem; align-items: center; margin: 0.4rem 0; }
  .grid input { width: 100%; box-sizing: border-box; }
  .check { display: flex; gap: 0.4rem; align-items: center; margin: 0.3rem 0; }
  .link { background: none; border: none; padding: 0; color: var(--accent, inherit); text-decoration: underline; cursor: pointer; }
</style>
