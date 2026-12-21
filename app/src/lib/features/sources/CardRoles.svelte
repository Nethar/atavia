<script lang="ts">
  // Karta osoby: kde byla osoba kmotrem, svědkem nebo oddávajícím u událostí jiných osob.
  import { detailLabel, eventLabel } from "$lib/labels";
  import type { EventRole } from "$lib/types";
  import { tx } from "./texts";

  let { roles, onselect }: { roles: EventRole[]; onselect: (id: number) => void } = $props();
</script>

{#if roles.length}
  <section>
    <h2>{tx().roles}</h2>
    <dl class="roles">
      {#each roles as r, i (i)}
        <dt>{tx().roleLine(detailLabel(r.role, r.event_kind), eventLabel(r.event_kind))}</dt>
        <dd>
          {#each r.people as p, j (p.id)}{#if j}, {/if}<button class="link" onclick={() => onselect(p.id)}>{p.name}</button>{/each}
          {#if r.date}<span class="muted">({r.date})</span>{/if}
        </dd>
      {/each}
    </dl>
  </section>
{/if}

<style>
  .roles { display: grid; grid-template-columns: max-content 1fr; gap: 0.25rem 1rem; margin: 0.25rem 0; }
  dt { color: var(--muted); }
  dd { margin: 0; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; }
  .muted { color: var(--muted); }
</style>
