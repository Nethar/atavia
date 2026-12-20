<script lang="ts">
  // Údaje pramene: název, původce, archiv, signatura, odkaz a poznámka.
  import { tx } from "./texts";
  import OpenLink from "./OpenLink.svelte";
  import type { SourceData } from "./state.svelte";

  let { data = $bindable() }: { data: SourceData } = $props();
</script>

<div class="form">
  <label>{tx().sourceTitle}
    <!-- svelte-ignore a11y_autofocus -->
    <input bind:value={data.title} placeholder={tx().titlePlaceholder} autofocus />
  </label>
  <label>{tx().author}<input bind:value={data.author} placeholder={tx().authorPlaceholder} /></label>
  <div class="two">
    <label>{tx().repository}<input bind:value={data.repository} placeholder={tx().repositoryPlaceholder} list="source-repos" /></label>
    <label>{tx().callNumber}<input bind:value={data.call_number} /></label>
  </div>
  <label>{tx().url}<span class="url"><input bind:value={data.url} placeholder="https://…" /><OpenLink url={data.url} /></span></label>
  <label>{tx().note}<textarea rows="2" bind:value={data.note}></textarea></label>
</div>

<style>
  .form { display: flex; flex-direction: column; gap: 0.5rem; }
  label { display: flex; flex-direction: column; gap: 0.15rem; font-size: 0.85rem; color: var(--muted); }
  input, textarea { color: var(--fg); font-size: 0.95rem; }
  .url { display: flex; align-items: center; gap: 0.25rem; }
  .url input { flex: 1; min-width: 0; }
  .two { display: grid; grid-template-columns: 2fr 1fr; gap: 0.5rem; }
</style>
