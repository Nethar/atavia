<script lang="ts">
  // Krajní místa rodokmenu a žebříčky deseti nejčastějších.
  import { rankings, type ExtremePlace, type Highlights } from "./highlights";
  import type { StatPerson } from "./stats";
  import { tx } from "./texts";

  let { data, go }: { data: Highlights; go: (id: number) => void } = $props();

  /** Kolik osob je u místa vidět rovnou. */
  const SHOWN = 6;
  let expanded = $state<string | null>(null);
  const lists = $derived(rankings(data));
  const visible = (e: ExtremePlace) => (expanded === e.side ? e.persons : e.persons.slice(0, SHOWN));
</script>

{#snippet people(list: StatPerson[])}
  {#each list as p, i (p.id)}{#if i > 0}{", "}{/if}<button class="person" onclick={() => go(p.id)}>{p.name}</button>{/each}
{/snippet}

<h3>{tx().extremes}</h3>
{#if data.extremes.length}
  <div class="places">
    {#each data.extremes as e (e.side)}
      {@const rest = e.count - visible(e).length}
      <section class="place">
        <span class="side">{tx().sides[e.side]}</span>
        <strong>{e.place}</strong>
        {#if e.area.length}<span class="muted">{e.area.join(" · ")}</span>{/if}
        <p>
          {@render people(visible(e))}
          {#if rest && expanded !== e.side}<button class="person" onclick={() => (expanded = e.side)}>{tx().more(rest)}</button>
          {:else if rest}<span class="muted">{tx().more(rest)}</span>{/if}
        </p>
      </section>
    {/each}
  </div>
{:else}
  <p class="muted">{tx().fewPlaces}</p>
{/if}

<div class="lists">
  {#each lists as r (r.title)}
    <section>
      <h3>{r.title}</h3>
      <ol>{#each r.rows as n (n.name)}<li>{n.name} <span class="muted">{n.count}×</span></li>{/each}</ol>
    </section>
  {/each}
  {#if data.large_families.length}
    <section>
      <h3>{tx().largeFamilies}</h3>
      <ol>
        {#each data.large_families as f, i (i)}<li>{@render people(f.partners)} <span class="muted">{tx().children(f.children)}</span></li>{/each}
      </ol>
    </section>
  {/if}
</div>
{#if !lists.length && !data.large_families.length}<p class="muted">{tx().fewRanked}</p>{/if}

<style>
  h3 { margin: 0 0 0.4rem; font-size: 0.95rem; }
  .places { display: grid; grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr)); gap: 0.5rem; }
  .place { border: 1px solid var(--border); border-radius: 0.5rem; padding: 0.6rem 0.8rem; display: flex; flex-direction: column; font-size: 0.88rem; }
  .place strong { font-size: 1.1rem; }
  .place p { margin: 0.4rem 0 0; }
  .side { font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted); }
  .lists { display: grid; grid-template-columns: repeat(auto-fit, minmax(17rem, 1fr)); gap: 1rem 1.5rem; margin-top: 1.2rem; }
  ol { margin: 0; padding-left: 1.6rem; font-size: 0.88rem; }
  .muted { color: var(--muted); }
  .person { border: none; background: transparent; padding: 0; color: var(--accent); text-align: left; font: inherit; }
  .person:hover { text-decoration: underline; }
</style>
