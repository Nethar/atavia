<script lang="ts">
  // Zaplněnost vývodu: po generacích pruh s procenty a kolik míst je známo.
  import { tx as gapsTx } from "../gaps/texts";
  import { locale } from "$lib/i18n";
  import { fillPercent, share, type PedigreeFill } from "./stats";
  import { tx } from "./texts";

  let { data }: { data: PedigreeFill } = $props();
  const n = (v: number) => v.toLocaleString(locale());
</script>

{#if data.generations.length === 0}
  <p class="muted">{tx().fillNone}</p>
{:else}
  <table>
    <tbody>
      {#each data.generations as g (g.generation)}
        <tr>
          <th scope="row">{gapsTx().generation(g.generation)}</th>
          <td class="track"><span style:width="{share(g.known, g.expected)}%"></span></td>
          <td class="num">{fillPercent(g.known, g.expected)}</td>
          <td class="muted">{tx().fillKnown(n(g.known), n(g.expected))}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  <p class="total"><strong>{tx().fillTotal(data.generations.length, n(data.known), n(data.expected), fillPercent(data.known, data.expected))}</strong></p>
  {#if data.repeated}<p>{tx().fillRepeated(data.repeated)}</p>{/if}
  <p class="muted small">{tx().fillNote}</p>
{/if}

<style>
  table { border-collapse: collapse; width: 100%; max-width: 44rem; font-size: 0.88rem; }
  th, td { padding: 0.25rem 0.5rem 0.25rem 0; white-space: nowrap; }
  th { text-align: left; font-weight: 500; }
  .track { width: 55%; }
  .track span { display: block; height: 0.8rem; min-width: 1px; background: var(--accent); border-radius: 0 4px 4px 0; }
  .num { text-align: right; font-variant-numeric: tabular-nums; }
  p { margin: 0.6rem 0 0; }
  .muted { color: var(--muted); }
  .small { font-size: 0.85rem; }
</style>
