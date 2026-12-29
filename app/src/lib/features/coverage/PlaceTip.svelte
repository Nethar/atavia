<script lang="ts">
  // Bublina políčka ve vějíři s volbou Pokrytí: kdo tam je, nebo komu tam chybí rodič.
  import { displayName, lifespan } from "$lib/labels";
  import type { FanSegment } from "../fan-chart/fanLayout";
  import { tx } from "./texts";

  let { segment, x, y, flip, onopen }: { segment: FanSegment; x: number; y: number; /** Doleva od bodu (u pravého okraje). */ flip: boolean; onopen: (id: number) => void } = $props();

  const g = $derived(segment.generation);
  const gap = $derived(segment.gap);
  const person = $derived((segment.slot ?? gap?.child)?.person ?? null);
  const heading = $derived(
    !gap ? tx().generation(g) : gap.closed ? tx().closedPlace(g) : !gap.direct ? tx().missingPlace(g) : gap.father ? tx().missingFather(g) : tx().missingMother(g),
  );
  const why = $derived(!gap ? "" : gap.closed ? tx().closedAt : gap.direct ? tx().missingAt : tx().missingFrom);
</script>

{#if person}
  <div class="place" style:left="{x}px" style:top="{y}px" style:transform="translate({flip ? '-100%' : '0'}, -100%)" data-place-tip>
    <strong>{heading}</strong>
    <span>{why} <button onclick={() => onopen(person.id)} title={tx().openCard}>{displayName(person)}</button> <span class="years">{lifespan(person)}</span></span>
  </div>
{/if}

<style>
  .place {
    position: absolute; z-index: 4; display: flex; flex-direction: column; gap: 0.15rem; padding: 0.5rem 0.75rem;
    width: max-content; max-width: 20rem; font-size: 0.88rem; background: var(--panel); border: 1px solid var(--border-strong);
    border-radius: var(--radius); box-shadow: var(--shadow);
  }
  button { border: none; background: none; padding: 0; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; }
  .years { white-space: nowrap; }
</style>
