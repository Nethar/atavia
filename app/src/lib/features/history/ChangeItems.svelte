<script lang="ts">
  // Výpis změněných údajů rozbalené úpravy: „Narození: 1850 → 12.3.1851“, po osobách.
  import { itemLabel, itemValues } from "./describe";
  import type { ChangeDetail, ChangeItem } from "./history";
  import { tx } from "./texts";

  let { detail, title, undone = false }: { detail: ChangeDetail | null | undefined; /** Popis úpravy: jméno, které v něm je, se neopakuje. */ title: string; /** Úprava je vrácená zpět, v rodokmenu tedy není. */ undone?: boolean } = $props();

  const groups = $derived.by(() => {
    const out: { who: string; person?: number; items: ChangeItem[] }[] = [];
    for (const i of detail?.items ?? []) {
      const last = out[out.length - 1];
      if (last && last.who === i.who && last.person === i.person) last.items.push(i);
      else out.push({ who: i.who, person: i.person, items: [i] });
    }
    return out;
  });
  const counts = $derived.by(() => {
    const p = detail?.people;
    if (!p) return [];
    return [p.added && tx().peopleAdded(p.added), p.changed && tx().peopleChanged(p.changed), p.removed && tx().peopleRemoved(p.removed)].filter(Boolean);
  });
  const named = $derived(groups.length > 1 || (groups[0] && !title.includes(groups[0].who)));
</script>

{#if !detail}
  <p class="muted">{tx().old}</p>
{:else if detail.large}
  {#if counts.length}<p>{counts.join(" · ")}</p>{/if}
  <p class="muted">{undone ? tx().largeUndone : tx().large}</p>
{:else if !detail.items.length}
  <p class="muted">{tx().nothing}</p>
{:else}
  {#each groups as g, n (n)}
    {#if named}<h4>{g.who || tx().unnamed}</h4>{/if}
    <dl>
      {#each g.items as item, i (i)}
        {@const v = itemValues(item)}
        <dt>{itemLabel(item)}</dt>
        <dd>
          {#if v.note}<span class="muted">{v.note}</span>{/if}
          {#if v.old !== null}<del>{v.old}</del>{/if}
          {#if v.old !== null && v.new !== null}<span class="arrow" aria-hidden="true">→</span>{/if}
          {#if v.new !== null}<ins>{v.new}</ins>{/if}
        </dd>
      {/each}
    </dl>
  {/each}
  {#if detail.more}<p class="muted">{tx().more(detail.more)}</p>{/if}
{/if}

<style>
  .muted { color: var(--muted); }
  p { margin: 0.2rem 0; font-size: 0.9rem; }
  h4 { margin: 0.5rem 0 0.15rem; font-size: 0.9rem; }
  h4:first-child { margin-top: 0; }
  dl { display: grid; grid-template-columns: minmax(8rem, 14rem) 1fr; gap: 0.2rem 0.9rem; margin: 0; font-size: 0.9rem; }
  dt { color: var(--muted); }
  dd { margin: 0; white-space: pre-line; overflow-wrap: anywhere; }
  del { color: var(--muted); text-decoration-color: color-mix(in srgb, var(--muted) 60%, transparent); }
  ins { text-decoration: none; font-weight: 600; }
  .arrow { color: var(--muted); margin: 0 0.25rem; }
</style>
