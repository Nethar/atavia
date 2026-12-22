<script lang="ts">
  // Dětská úmrtnost: počty s procenty, po rozbalení seznam zemřelých dětí.
  import type { ChildMortality } from "./highlights";
  import { childDeathText, mortalityRows } from "./stats";
  import { tx } from "./texts";

  let { data, go }: { data: ChildMortality; go: (id: number) => void } = $props();

  const rows = $derived(mortalityRows(data));
  // dlouhý seznam se vykreslí, až když ho uživatel otevře
  let opened = $state([false, false]);
</script>

<section class="mortality">
  <h3>{tx().childMortality}</h3>
  {#each rows as r, i (i)}
    {#if r.dead.length}
      <details bind:open={opened[i]}>
        <summary>{r.label}: <strong>{r.value}</strong></summary>
        {#if opened[i]}
          <ul>
            {#each r.dead as c (c.person.id)}
              <li><button class="person" onclick={() => go(c.person.id)}>{c.person.name}</button> <span class="muted">({childDeathText(c)})</span></li>
            {/each}
          </ul>
        {/if}
      </details>
    {:else}
      <p>{r.label}: <strong>{r.value}</strong></p>
    {/if}
  {/each}
  <p class="muted">{tx().childMortalityNote(data.total)}</p>
</section>

<style>
  h3 { margin: 1rem 0 0.4rem; font-size: 0.95rem; }
  .mortality { font-size: 0.88rem; }
  p, details { margin: 0.3rem 0; }
  summary { cursor: pointer; }
  ul { margin: 0.3rem 0 0.6rem; padding-left: 1.6rem; }
  .muted { color: var(--muted); }
  .person { border: none; background: transparent; padding: 0; color: var(--accent); text-align: left; font: inherit; }
  .person:hover { text-decoration: underline; }
</style>
