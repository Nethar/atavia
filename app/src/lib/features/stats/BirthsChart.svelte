<script lang="ts">
  // Graf narození: sloupce po desetiletích nebo po stoletích.
  import { bornIn, type Births, type BirthsBy } from "./stats";
  import { tx } from "./texts";

  let { data }: { data: Births } = $props();

  let by = $state<BirthsBy>(localStorage.getItem("statsBirths") === "centuries" ? "centuries" : "decades");
  $effect(() => localStorage.setItem("statsBirths", by));

  const periods = $derived(data[by]);
  const max = $derived(Math.max(1, ...periods.map((p) => p.count)));
</script>

<div class="head">
  <h3>{tx().births}</h3>
  <div class="switch" role="group" aria-label={tx().births}>
    <button class:active={by === "decades"} aria-pressed={by === "decades"} onclick={() => (by = "decades")}>{tx().byDecade}</button>
    <button class:active={by === "centuries"} aria-pressed={by === "centuries"} onclick={() => (by = "centuries")}>{tx().byCentury}</button>
  </div>
</div>
<!-- svelte-ignore a11y_no_noninteractive_tabindex (posouvání klávesnicí) -->
<div class="columns" role="group" aria-label={by === "decades" ? tx().byDecade : tx().byCentury} tabindex="0">
  {#each periods as p, i (i)}
    <div class="column" class:gap={p.gap} title={bornIn(p)}>
      <span class="value">{p.count || ""}</span>
      <span class="fill" style:--share={p.count / max}></span>
      <span class="label">{p.label}</span>
    </div>
  {/each}
</div>

<style>
  .head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.5rem; margin: 1rem 0 0.4rem; }
  h3 { margin: 0; font-size: 0.95rem; }
  .switch { display: inline-flex; border: 1px solid var(--border); border-radius: 0.4rem; overflow: hidden; }
  .switch button { border: none; border-radius: 0; background: transparent; font-size: 0.85rem; padding: 0.2rem 0.7rem; }
  .switch button.active { background: color-mix(in srgb, var(--accent) 18%, transparent); font-weight: 600; }
  /* sloupce jsou stejně široké, při velkém počtu se graf posouvá do strany */
  .columns { display: flex; gap: 2px; height: 11rem; overflow-x: auto; font-size: 0.75rem; font-variant-numeric: tabular-nums; }
  .column { flex: 1 0 2rem; max-width: 7rem; display: flex; flex-direction: column; justify-content: flex-end; text-align: center; }
  /* zbytek výšky zabírá počet nad sloupcem a popisek pod ním */
  .fill { flex: none; height: calc((100% - 2.8rem) * var(--share)); margin: 0 12%; background: var(--accent); border-radius: 4px 4px 0 0; }
  .column:hover .fill { filter: brightness(1.12); }
  .value { color: var(--muted); }
  .label { flex: none; border-top: 1px solid var(--border); color: var(--muted); padding-top: 0.15rem; }
</style>
