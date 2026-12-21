<script lang="ts">
  // Počet generací na liště stromu: ▲ (předci) nebo ▼ (potomci), −, číslo a +.
  let {
    value = $bindable(),
    min = 1,
    max = 30,
    arrow,
    title,
    fewer,
    more,
  }: { value: number; min?: number; max?: number; arrow: "▲" | "▼"; title: string; fewer: string; more: string } = $props();

  const n = $derived(Math.min(max, Math.max(min, Math.round(Number(value) || min))));
</script>

<span class="stepper" {title}>
  <span class="arrow" aria-hidden="true">{arrow}</span>
  <button onclick={() => (value = Math.max(min, n - 1))} disabled={n <= min} aria-label={fewer}>−</button>
  <input type="number" {min} {max} bind:value aria-label={title} />
  <button onclick={() => (value = Math.min(max, n + 1))} disabled={n >= max} aria-label={more}>+</button>
</span>

<style>
  .stepper { display: inline-flex; align-items: center; border: 1px solid var(--border); border-radius: var(--radius); background: var(--panel); }
  .arrow { padding: 0 0.15rem 0 0.4rem; color: var(--muted); font-size: 0.8rem; }
  .stepper button { border: none; background: transparent; padding: 0.2rem 0.45rem; min-width: 1.6rem; }
  .stepper button:hover:not(:disabled) { background: var(--panel-2); }
  .stepper input { border: none; background: transparent; box-sizing: border-box; width: 1.9rem; padding: 0.25rem 0; text-align: center; appearance: textfield; -moz-appearance: textfield; }
  .stepper input::-webkit-inner-spin-button, .stepper input::-webkit-outer-spin-button { -webkit-appearance: none; margin: 0; }
</style>
