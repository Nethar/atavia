<script lang="ts">
  // Zaškrtávací políčka zemí, kde uživatel pátrá (Nastavení → Ostatní a události časové osy).
  import { COUNTRIES, type Country } from "./choice";
  import { countries, setCountries } from "./state.svelte";
  import { tx } from "./texts";

  let { onchange }: { onchange?: () => void } = $props();

  function toggle(c: Country, on: boolean) {
    setCountries(COUNTRIES.filter((x) => (x === c ? on : countries().includes(x))));
    onchange?.();
  }
</script>

<div class="countries" role="group" aria-label={tx().title}>
  {#each COUNTRIES as c (c)}
    <label>
      <input type="checkbox" checked={countries().includes(c)} onchange={(e) => toggle(c, e.currentTarget.checked)} />
      {tx().names[c]}
    </label>
  {/each}
</div>

<style>
  .countries { display: flex; gap: 1rem; flex-wrap: wrap; margin: 0.25rem 0; }
  label { display: inline-flex; gap: 0.4rem; align-items: center; }
</style>
