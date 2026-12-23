<script lang="ts">
  // Svatby a rodiče: nejmladší a nejstarší nevěsta, matka, babička …, nejdelší manželství.
  import type { RecordGroup } from "./highlights";
  import { tx } from "./texts";

  let { groups, go }: { groups: RecordGroup[]; go: (id: number) => void } = $props();
</script>

<h3>{tx().familyRecords}</h3>
<table>
  {#each groups as g (g.title)}
    <tbody>
      <tr><th class="group" colspan="3" scope="rowgroup">{g.title} <span>{g.note}</span></th></tr>
      {#each g.records as r (r.label)}
        <tr>
          <th scope="row">{r.label}</th>
          <td>{#each r.persons as p, i (p.id)}{#if i > 0}{", "}{/if}<button onclick={() => go(p.id)}>{p.name}</button>{/each}</td>
          <td>{r.value}</td>
        </tr>
      {/each}
    </tbody>
  {/each}
</table>

<style>
  h3 { margin: 1rem 0 0.4rem; font-size: 0.95rem; }
  table { border-collapse: collapse; width: 100%; font-size: 0.88rem; }
  th, td { text-align: left; vertical-align: top; padding: 0.3rem 0.4rem; border-bottom: 1px solid var(--border); }
  th { font-weight: 500; color: var(--muted); }
  td:last-child { white-space: nowrap; }
  .group { padding-top: 0.7rem; font-weight: 600; color: var(--text); }
  tbody:first-child .group { padding-top: 0.3rem; }
  .group span { margin-left: 0.4rem; font-weight: 400; color: var(--muted); }
  button { border: none; background: transparent; padding: 0; color: var(--accent); text-align: left; }
  button:hover { text-decoration: underline; }
</style>
