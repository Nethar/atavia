<script lang="ts">
  // Prameny u události nebo osoby ve formuláři: pramen, strana a odkaz na snímek.
  import type { Citation } from "$lib/types";
  import NewSourceDialog from "./NewSourceDialog.svelte";
  import CitationImage from "./CitationImage.svelte";
  import OpenLink from "./OpenLink.svelte";
  import { sourceLabel, sourcesState } from "./state.svelte";
  import { tx } from "./texts";

  let {
    citations = $bindable(),
    compact = false,
  }: {
    citations: Citation[] | null | undefined;
    /** Jen odkaz „+ Pramen“ bez vlastního řádku (pod událostí). */
    compact?: boolean;
  } = $props();

  /** Citace, pro kterou se zakládá nový pramen. */
  let creatingFor: Citation | null = $state(null);

  function add() {
    if (!citations) citations = [];
    const last = citations.at(-1)?.source ?? sourcesState.list[0]?.id ?? 0;
    citations.push({ source: last, page: "", url: "", note: "" });
    if (!sourcesState.list.length) creatingFor = citations.at(-1)!;
  }

  function pick(c: Citation, value: string) {
    if (value === "__new") creatingFor = c;
    else c.source = Number(value);
  }
</script>

{#each citations ?? [] as c, i (i)}
  <div class="citation">
    {#if c.media != null}
      <CitationImage media={c.media} onerror={() => {}} onremove={() => (c.media = null)} />
    {/if}
    <select value={String(c.source)} onchange={(e) => pick(c, e.currentTarget.value)} title={tx().sources}>
      {#if !sourcesState.list.some((s) => s.id === c.source)}<option value={String(c.source)}>{tx().choose}</option>{/if}
      {#each sourcesState.list as s (s.id)}<option value={String(s.id)}>{sourceLabel(s)}</option>{/each}
      <option value="__new">{tx().newSource}</option>
    </select>
    <input class="page" bind:value={c.page} placeholder={tx().page} />
    <input class="url" bind:value={c.url} placeholder={tx().scan} />
    <OpenLink url={c.url} />
    <button class="icon" title={tx().removeCitation} onclick={() => citations?.splice(i, 1)}>✕</button>
  </div>
{/each}
<button class="link" class:compact onclick={add}>{tx().addCitation}</button>

{#if creatingFor}
  {@const target = creatingFor}
  <NewSourceDialog
    oncreated={(id) => (target.source = id)}
    onclose={() => {
      // pramen se nezaložil: prázdnou citaci bez pramene zahodit
      if (citations && !sourcesState.list.some((s) => s.id === target.source)) {
        const i = citations.indexOf(target);
        if (i >= 0) citations.splice(i, 1);
      }
      creatingFor = null;
    }}
  />
{/if}

<style>
  .citation { display: flex; gap: 0.4rem; align-items: center; }
  select { flex: 2; min-width: 0; }
  .page { flex: 1; min-width: 0; }
  .url { flex: 1.3; min-width: 0; }
  .icon { border: none; background: transparent; color: var(--muted); padding: 0.2rem 0.4rem; }
  .link { border: none; background: transparent; color: var(--accent); padding: 0; font-size: 0.85rem; align-self: flex-start; }
</style>
