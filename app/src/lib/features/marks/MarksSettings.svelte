<script lang="ts">
  // Oddíl okna Nastavení: zvýraznění přímých předků a dětí zemřelých v útlém věku.
  import { untrack } from "svelte";
  import type { SettingsProps } from "../types";
  import { markPrefs, saveMarkPrefs } from "./marks.svelte";
  import { tx } from "./texts";

  let { onsave }: SettingsProps = $props();
  let prefs = $state({ ...markPrefs });
  untrack(() => onsave)(() => saveMarkPrefs($state.snapshot(prefs)));
</script>

<label class="check">
  <input id="marks-ancestors" type="checkbox" bind:checked={prefs.ancestors} />
  {tx().ancestors}
</label>
<p class="muted small hint">{tx().ancestorsHint}</p>
<label class="check">
  <input id="marks-young" type="checkbox" bind:checked={prefs.young} />
  {tx().youngBefore}
  <input id="marks-young-age" class="age" type="number" min="1" max="30" bind:value={prefs.youngAge} disabled={!prefs.young} />
  {tx().youngAfter}
</label>
<p class="muted small hint">{tx().youngHint}</p>

<style>
  .check { display: flex; gap: 0.4rem; align-items: center; margin: 0.25rem 0; flex-wrap: wrap; }
  .age { width: 4rem; }
  .hint { margin: 0 0 0.4rem 1.4rem; }
</style>
