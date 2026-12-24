<script lang="ts">
  // Co se ze snímků pramene vytiskne: jen část označená rámečkem, nebo celá stránka, a jestli
  // z víc fotek jednoho zápisu jen ty hlavní, nebo všechny.
  import { tx } from "./texts";

  let { crop = $bindable(), all = $bindable(), disabled = false }: { crop: boolean; all: boolean; disabled?: boolean } = $props();
  const uid = $props.id();
</script>

<span class="crop" class:disabled>
  <span class="choice" title={tx().scanCropTitle}>
    <label><input type="radio" name={uid} checked={crop} {disabled} onchange={() => (crop = true)} /> {tx().scanCropped}</label>
    <label><input type="radio" name={uid} checked={!crop} {disabled} onchange={() => (crop = false)} /> {tx().scanWhole}</label>
  </span>
  <label title={tx().scanAllTitle}><input type="checkbox" bind:checked={all} {disabled} /> {tx().scanAll}</label>
</span>

<style>
  .crop, .choice { display: flex; flex-direction: column; gap: 0.15rem; }
  .crop { margin-left: 1.6rem; font-size: 0.9em; }
  .disabled { color: var(--muted); }
</style>
