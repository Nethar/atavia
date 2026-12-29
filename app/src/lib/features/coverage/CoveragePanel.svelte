<script lang="ts">
  // Panel vpravo vedle vějíře s volbou Pokrytí: souhrnná čísla a pruhy po generacích.
  import { locale } from "$lib/i18n";
  import { tx as gapsTx } from "../gaps/texts";
  import { coveragePercent, coverageRows, coverageTotal, type Coverage } from "./coverage";
  import { missingRequest } from "./request.svelte";
  import { tx } from "./texts";

  let { data, person, shown }: { data: Coverage; person: number; /** Kolik generací vějíř ukazuje. */ shown: number } = $props();

  const rows = $derived(coverageRows(data.generations));
  const total = $derived(coverageTotal(data.generations, shown));
  const n = (v: number) => v.toLocaleString(locale());
</script>

<aside class="coverage" aria-label={tx().title}>
  {#if !data.people}
    <p class="muted">{tx().none}</p>
  {:else}
    <div class="numbers">
      <div data-coverage="people">
        <strong>{n(data.people)}</strong>
        <span>{tx().people(data.people)}</span>
        <span class="muted" title={tx().documentedTitle}>{tx().documented(n(data.documented))}</span>
      </div>
      <div data-coverage="total">
        <strong>{coveragePercent(total.known, total.expected)}</strong>
        <span>{tx().upTo(total.upTo)}</span>
        <span class="muted">{tx().ofPossible(n(total.known), n(total.expected))}</span>
      </div>
    </div>
  {/if}
  <h3>{tx().byGeneration}</h3>
  <ul>
    {#each rows as r (r.from)}
      <li data-generation={r.from}>
        <span class="name">{r.to === null ? tx().andOlder(r.from) : gapsTx().generation(r.from)}</span>
        <span class="pct">{coveragePercent(r.known, r.expected)}</span>
        <span class="track"><span style:width="{(r.known * 100) / r.expected}%"></span></span>
        <span class="count muted">{tx().ofCount(n(r.known), n(r.expected))}</span>
        {#if r.done}
          <span class="done">{tx().done}</span>
        {:else if r.remaining}
          <button class="link" title={tx().remainingTitle} onclick={() => (missingRequest.filter = { person, from: r.from, to: r.to })}>{tx().remaining(n(r.remaining))}</button>
        {/if}
      </li>
    {/each}
  </ul>
  <p class="muted small">{tx().hint}</p>
</aside>

<style>
  .coverage {
    width: 18.5rem; flex: none; box-sizing: border-box; overflow-y: auto; padding: 0.9rem;
    background: var(--panel); border-left: 1px solid var(--border); font-size: 0.88rem;
  }
  .numbers { display: grid; grid-template-columns: 1fr 1fr; gap: 0.75rem; }
  .numbers div { display: flex; flex-direction: column; }
  .numbers strong { font-size: 1.9rem; line-height: 1.15; font-variant-numeric: tabular-nums; }
  .numbers .muted { font-size: 0.82rem; }
  h3 { margin: 1rem 0 0.4rem; font-size: 0.95rem; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: 1fr auto; gap: 0.1rem 0.5rem; padding: 0.22rem 0; }
  li + li { border-top: 1px solid var(--border); }
  .pct { font-weight: 600; text-align: right; font-variant-numeric: tabular-nums; }
  .track { grid-column: 1 / -1; height: 0.5rem; border-radius: 0.25rem; overflow: hidden; background: color-mix(in srgb, var(--accent) 16%, var(--panel)); }
  .track span { display: block; height: 100%; background: var(--accent); }
  .count { font-variant-numeric: tabular-nums; }
  .done { color: var(--ok); font-weight: 600; text-align: right; }
  .link { border: none; background: none; padding: 0; color: var(--accent); text-decoration: underline; text-align: right; cursor: pointer; }
  .muted { color: var(--muted); }
  .small { font-size: 0.8rem; margin: 0.8rem 0 0; }
</style>
