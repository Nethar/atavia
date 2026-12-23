<script lang="ts">
  // Co se ze snímku pramene vytiskne: jen část označená rámečkem, nebo celá stránka.
  import { tx } from "./texts";

  let { crop = $bindable(), disabled = false }: { crop: boolean; disabled?: boolean } = $props();
  const uid = $props.id();
</script>

<span class="crop" class:disabled title={tx().scanCropTitle}>
  <label><input type="radio" name={uid} checked={crop} {disabled} onchange={() => (crop = true)} /> {tx().scanCropped}</label>
  <label><input type="radio" name={uid} checked={!crop} {disabled} onchange={() => (crop = false)} /> {tx().scanWhole}</label>
</span>

<style>
  .crop { display: flex; flex-direction: column; gap: 0.15rem; margin-left: 1.6rem; font-size: 0.9em; }
  .disabled { color: var(--muted); }
</style>
